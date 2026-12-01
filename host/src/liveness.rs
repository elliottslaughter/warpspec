//! The liveness pass for generated models whose PROPERTIES go beyond `[]P`: a breadth-first
//! search that counts, checks and fails exactly as `generated::cpu_bfs` does while it records
//! the state graph, then a search of each liveness check's product with its tableau for a
//! fair accepting cycle
//!
//! The graph has a node per distinct state and an edge per distinct step, including the
//! stuttering step `s -> s` every state has under `[][Next]_vars`. Successors the CONSTRAINT
//! or ACTION_CONSTRAINT prunes are not in it, as they are not in TLC's. Property conjuncts that
//! are state predicates are checked on the initial states and `[][A]_v` conjuncts on every
//! step Next generates, both during the search, as TLC checks them
//!
//! A check holds when no strongly connected subgraph of the product is reachable, has a cycle,
//! meets every acceptance set of the tableau and is fair. `WF_v(A)` holds on a subgraph that
//! has an `<<A>>_v` step or a state where `ENABLED <<A>>_v` is false. `SF_v(A)` holds on one
//! that has an `<<A>>_v` step or no state where `ENABLED <<A>>_v` is true; otherwise its states
//! where it is enabled are removed and what remains is searched again, until nothing changes

use std::collections::HashMap;
use std::collections::VecDeque;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use color_eyre::eyre::{Result, bail};
use serde_json::{Value, json};

use crate::generated::{GenSink, Spec, check, first_failure, summary};
use crate::{ERR_DEADLOCK, ERR_ENCODING, ERR_INVARIANT, Totals};

/// Fingerprints are hashes already, so the map uses them as they are
#[derive(Default)]
struct FpHasher(u64);

impl Hasher for FpHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 << 8) ^ u64::from(b);
        }
    }

    fn write_u64(&mut self, x: u64) {
        self.0 = x;
    }
}

type FpMap = HashMap<u64, u32, BuildHasherDefault<FpHasher>>;

/// The explored state graph: states by dense id in BFS order, each state's atom bits, and per
/// state a run of distinct successors with each step's atom bits
struct Graph<St> {
    states: Vec<St>,
    /// `sw` words of state atom bits per state
    sbits: Vec<u64>,
    /// state i's successors are `dst[off[i]..off[i + 1]]`
    off: Vec<usize>,
    dst: Vec<u32>,
    /// `ew` words of step atom bits per edge
    ebits: Vec<u64>,
    init: Vec<u32>,
    sw: usize,
    ew: usize,
}

impl<St> Graph<St> {
    /// Bytes the graph holds, with `index` mapping its fingerprints
    fn bytes(&self, index: &FpMap) -> usize {
        self.states.capacity() * size_of::<St>()
            + (self.sbits.capacity() + self.ebits.capacity()) * 8
            + self.off.capacity() * size_of::<usize>()
            + self.dst.capacity() * 4
            + index.capacity() * 16
    }

    fn state_bit(&self, s: u32, atom: u32) -> bool {
        self.sbits[s as usize * self.sw + atom as usize / 64] >> (atom % 64) & 1 != 0
    }

    fn step_bit(&self, e: usize, atom: u32) -> bool {
        self.ebits[e * self.ew + atom as usize / 64] >> (atom % 64) & 1 != 0
    }

    /// Whether literal `l` (`atom << 2 | step << 1 | positive`) holds at state `s`, or on edge
    /// `e` for a step literal
    fn lit(&self, l: u32, s: u32, e: usize) -> bool {
        let atom = l >> 2;
        let v = if l & 2 != 0 {
            self.step_bit(e, atom)
        } else {
            self.state_bit(s, atom)
        };
        v == (l & 1 != 0)
    }
}

/// What one expansion worker produced: per expanded state its successors, each with its
/// fingerprint, the new state when the map did not hold it yet, and its step atom bits
impl<St> Expansion<St> {
    fn bytes(&self) -> usize {
        self.runs.capacity() * size_of::<(u32, usize, usize)>()
            + (self.fps.capacity() + self.ebits.capacity()) * 8
            + self.fresh_ix.capacity() * 4
            + self.fresh.capacity() * size_of::<St>()
    }
}

/// The most memory the recorded graph may take: three quarters of what the system had available
/// when the run began, so a graph too large for this machine stops the run with an error rather
/// than with the OOM killer, which may take other processes with it. None where
/// `/proc/meminfo` cannot be read
fn memory_budget() -> Option<usize> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = info.lines().find(|l| l.starts_with("MemAvailable:"))?;
    let kb: usize = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb / 4 * 3 * 1024)
}

/// Stops the run when the graph has outgrown `budget`
fn within(budget: Option<usize>, bytes: usize, states: usize) -> Result<()> {
    if let Some(b) = budget
        && bytes > b
    {
        bail!(
            "checker error: the liveness graph needs over {} MiB at {states} states, past the {} MiB budget (3/4 of available memory); run with --skip-liveness to check safety only",
            bytes >> 20,
            b >> 20
        );
    }
    Ok(())
}

struct Expansion<St> {
    /// (source id, first edge, edge count)
    runs: Vec<(u32, usize, usize)>,
    fps: Vec<u64>,
    /// index into `fresh`, or `u32::MAX` for a state the map already held
    fresh_ix: Vec<u32>,
    fresh: Vec<St>,
    ebits: Vec<u64>,
    gen_all: u64,
    gen_in: u64,
    err: u64,
    /// the first `[][A]_v` property a step violated or failed to evaluate
    action: Option<ActionFail>,
    /// a step atom whose evaluation raised an error (1-based)
    atom_err: u32,
}

/// How a step failed a PROPERTY's `[][A]_v` conjunct, by index into `LIVE_ACTION`
#[derive(Clone, Copy)]
enum ActionFail {
    Violated(usize),
    Error(usize),
}

/// The sink one expansion worker hands the model: it records each successor of `cur`
struct EdgeSink<'a, P: Spec> {
    cur: P::St,
    known: &'a FpMap,
    out: &'a mut Expansion<P::St>,
    ew: usize,
}

impl<P: Spec> EdgeSink<'_, P> {
    /// Records the step to `t`; `real` for a transition Next generated, not the stuttering
    /// step every behavior may take
    fn push(&mut self, t: &P::St, real: bool) {
        let fp = P::fingerprint(t);
        self.out.fps.push(fp);
        if self.known.contains_key(&fp) {
            self.out.fresh_ix.push(u32::MAX);
        } else {
            self.out.fresh_ix.push(self.out.fresh.len() as u32);
            self.out.fresh.push(*t);
        }
        let at = self.out.ebits.len();
        self.out.ebits.resize(at + self.ew, 0);
        let e = P::live_step(&self.cur, t, real, &mut self.out.ebits[at..]);
        if e != 0 && self.out.atom_err == 0 {
            self.out.atom_err = e;
        }
        if real && self.out.action.is_none() {
            // the model evaluates the conjuncts first and in order, stopping at an error, so
            // the first conjunct that errs or fails is the one TLC reports
            let bits = &self.out.ebits[at..];
            self.out.action = P::LIVE_ACTION.iter().enumerate().find_map(|(k, &(_, a))| {
                if e == a + 1 {
                    Some(ActionFail::Error(k))
                } else if bits[a as usize / 64] >> (a % 64) & 1 == 0 {
                    Some(ActionFail::Violated(k))
                } else {
                    None
                }
            });
        }
    }
}

impl<P: Spec> GenSink<P::St> for EdgeSink<'_, P> {
    fn generated(&mut self) {
        self.out.gen_all += 1;
    }

    fn emit(&mut self, s: &P::St) {
        self.out.gen_in += 1;
        self.push(s, true);
    }

    fn overflow(&mut self) {
        self.out.err |= ERR_ENCODING;
    }
}

/// Runs `f` over `lo..hi` on `threads` workers, each with its own state from `init`, in
/// chunks; returns the workers' states with each chunk's results in id order
fn par_range<S: Send>(
    lo: usize,
    hi: usize,
    threads: usize,
    init: impl Fn() -> S + Sync,
    f: impl Fn(&mut S, usize) + Sync,
) -> Vec<(usize, S)> {
    const CHUNK: usize = 256;
    let next = AtomicUsize::new(lo);
    let mut out: Vec<(usize, S)> = std::thread::scope(|sc| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                sc.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let a = next.fetch_add(CHUNK, Ordering::Relaxed);
                        if a >= hi {
                            break;
                        }

                        let mut st = init();
                        for i in a..(a + CHUNK).min(hi) {
                            f(&mut st, i);
                        }

                        done.push((a, st));
                    }

                    done
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("worker panicked"))
            .collect()
    });
    out.sort_by_key(|(a, _)| *a);
    out
}

/// A violation of a property, as the run reports it
struct Violation {
    status: &'static str,
    kind: &'static str,
    property: &'static str,
    lasso: Option<(u64, u64)>,
}

impl Violation {
    fn json(&self) -> Value {
        let mut v = json!({"status": self.status, "kind": self.kind, "property": self.property});
        if let Some((stem, cycle)) = self.lasso {
            v["lasso"] = json!({"stem": stem, "cycle": cycle});
        }
        v
    }
}

fn atom_error<P: Spec>(base: usize, code: u32) -> Result<()> {
    if code != 0 {
        let name = P::LIVE_ATOM_NAMES
            .get(base + code as usize - 1)
            .copied()
            .unwrap_or("?");
        bail!("checker error: error evaluating liveness atom {name}");
    }

    Ok(())
}

/// The liveness pass: the search with the graph recorded, then each check; one JSON object
/// whose `status` is `ok`, `property_violated` (an initial-state or `[][A]_v` conjunct) or
/// `liveness_violated`
pub fn run<P: Spec>(inline: bool, threads: usize) -> Result<Value> {
    let start = Instant::now();
    let sw = P::LIVE_STATE_ATOMS.div_ceil(64).max(1);
    let ew = P::LIVE_STEP_ATOMS.div_ceil(64).max(1);
    let mut g = Graph::<P::St> {
        states: Vec::new(),
        sbits: Vec::new(),
        off: vec![0],
        dst: Vec::new(),
        ebits: Vec::new(),
        init: Vec::new(),
        sw,
        ew,
    };
    let mut index = FpMap::default();
    let mut tot = Totals::default();
    let budget = memory_budget();

    // Init, through the same steps as the safety driver's seed
    for s in P::init() {
        tot.gen_in += 1;
        let fp = P::fingerprint(s);
        if let std::collections::hash_map::Entry::Vacant(v) = index.entry(fp) {
            v.insert(g.states.len() as u32);
            g.init.push(g.states.len() as u32);
            g.states.push(*s);
        }
    }

    tot.gen_all += P::INIT_GENERATED;
    let (err, inv, aerr) = admit::<P>(&mut g, 0, threads)?;
    // an invariant's failure comes before an atom's, as TLC checks invariants first
    check::<P>(err, inv)?;
    atom_error::<P>(0, aerr)?;
    tot.distinct = g.states.len() as u64;
    // TLC checks a property's state-predicate conjuncts on the initial states before it
    // explores any
    for &s in &g.init {
        if let Some(&(name, _)) = P::LIVE_INIT.iter().find(|&&(_, a)| !g.state_bit(s, a)) {
            let v = Violation {
                status: "property_violated",
                kind: "initial",
                property: name,
                lasso: None,
            };
            return Ok(report::<P>(&tot, &g, start, v.json(), None));
        }
    }

    let mut lo = 0;
    while lo < g.states.len() {
        let hi = g.states.len();
        tot.depth += 1;
        tot.widest = tot.widest.max((hi - lo) as u64);
        let parts = {
            let states = &g.states;
            let known = &index;
            par_range(
                lo,
                hi,
                threads,
                || Expansion::<P::St> {
                    runs: Vec::new(),
                    fps: Vec::new(),
                    fresh_ix: Vec::new(),
                    fresh: Vec::new(),
                    ebits: Vec::new(),
                    gen_all: 0,
                    gen_in: 0,
                    err: 0,
                    action: None,
                    atom_err: 0,
                },
                |out, i| {
                    let s = states[i];
                    let first = out.fps.len();
                    let mut sink = EdgeSink::<P> {
                        cur: s,
                        known,
                        out,
                        ew,
                    };
                    // the stuttering step, which every behavior may take
                    sink.push(&s, false);
                    if P::successors(&s, inline, &mut sink) == 0 && P::CHECK_DEADLOCK {
                        sink.out.err |= ERR_DEADLOCK;
                    }

                    let n = out.fps.len() - first;
                    out.runs.push((i as u32, first, n));
                },
            )
        };

        let level_bytes: usize = parts.iter().map(|(_, p)| p.bytes()).sum();
        within(budget, g.bytes(&index) + 2 * level_bytes, g.states.len())?;

        // successors get ids in the order a one-worker search would meet them
        let mut err = 0;
        let mut action = None;
        let mut atom_err = 0;
        for (_, p) in &parts {
            err |= p.err;
            tot.gen_all += p.gen_all;
            tot.gen_in += p.gen_in;
            action = action.or(p.action);
            if atom_err == 0 {
                atom_err = p.atom_err;
            }
        }

        let mut run: Vec<(u32, usize)> = Vec::new();
        for (_, p) in parts {
            for &(src, first, n) in &p.runs {
                debug_assert_eq!(src as usize + 1, g.off.len());
                run.clear();
                for e in first..first + n {
                    let fp = p.fps[e];
                    let id = match index.get(&fp) {
                        Some(&id) => id,
                        None => {
                            let ix = p.fresh_ix[e];
                            debug_assert_ne!(ix, u32::MAX);
                            let id = g.states.len() as u32;
                            g.states.push(p.fresh[ix as usize]);
                            index.insert(fp, id);
                            id
                        }
                    };
                    run.push((id, e));
                }

                // a step reached through several actions is one edge
                run.sort_unstable_by_key(|&(id, _)| id);
                run.dedup_by_key(|&mut (id, _)| id);
                for &(id, e) in run.iter() {
                    g.dst.push(id);
                    g.ebits.extend_from_slice(&p.ebits[e * ew..(e + 1) * ew]);
                }

                g.off.push(g.dst.len());
            }
        }

        let (ierr, inv, aerr) = admit::<P>(&mut g, hi, threads)?;
        check::<P>(err | ierr, inv)?;
        tot.distinct = g.states.len() as u64;
        // TLC checks a [][A]_v conjunct on each transition as it generates it, before it
        // evaluates any liveness predicate on the states reached
        match action {
            Some(ActionFail::Violated(k)) => {
                let v = Violation {
                    status: "property_violated",
                    kind: "action",
                    property: P::LIVE_ACTION[k].0,
                    lasso: None,
                };
                return Ok(report::<P>(&tot, &g, start, v.json(), None));
            }
            Some(ActionFail::Error(k)) => {
                atom_error::<P>(P::LIVE_STATE_ATOMS, P::LIVE_ACTION[k].1 + 1)?;
            }
            None => {}
        }
        atom_error::<P>(P::LIVE_STATE_ATOMS, atom_err)?;
        atom_error::<P>(0, aerr)?;

        lo = hi;
    }

    // the last level's states have no successors yet; they had none to find
    debug_assert_eq!(g.off.len(), g.states.len() + 1);
    let search_s = start.elapsed().as_secs_f64();
    let t_live = Instant::now();
    let mut product_nodes = 0u64;
    for (k, c) in P::LIVE_CHECKS.iter().enumerate() {
        let r = check_one::<P>(&g, c)?;
        product_nodes = product_nodes.max(r.nodes as u64);
        if let Some(lasso) = r.lasso {
            let v = Violation {
                status: "liveness_violated",
                kind: "temporal",
                property: c.0,
                lasso: Some(lasso),
            };
            let mut out = report::<P>(
                &tot,
                &g,
                start,
                v.json(),
                Some((search_s, t_live.elapsed().as_secs_f64(), product_nodes)),
            );
            out["check"] = json!(k);
            return Ok(out);
        }
    }

    Ok(report::<P>(
        &tot,
        &g,
        start,
        json!({"status": "ok"}),
        Some((search_s, t_live.elapsed().as_secs_f64(), product_nodes)),
    ))
}

/// Checks the invariants of states `from..` and records their state atoms; returns the error
/// bits and the first failed invariant's code, as the safety driver's sink would, and the
/// first state atom whose evaluation failed (1-based), which the caller reports in TLC's order
fn admit<P: Spec>(g: &mut Graph<P::St>, from: usize, threads: usize) -> Result<(u64, u32, u32)> {
    let sw = g.sw;
    let n = g.states.len();
    let parts = {
        let states = &g.states;
        par_range(
            from,
            n,
            threads,
            || (Vec::<u64>::new(), 0u64, 0u32, 0u32),
            |(bits, err, inv, aerr), i| {
                let s = &states[i];
                let c = P::invariants_hold(s);
                if c != 0 {
                    *err |= ERR_INVARIANT;
                    *inv = first_failure(*inv, c);
                }

                let at = bits.len();
                bits.resize(at + sw, 0);
                // only the first call admits the initial states
                let e = P::live_state(s, from == 0, &mut bits[at..]);
                if e != 0 && *aerr == 0 {
                    *aerr = e;
                }
            },
        )
    };
    let (mut err, mut inv, mut aerr) = (0, 0, 0);
    for (_, (bits, e, i, a)) in parts {
        g.sbits.extend_from_slice(&bits);
        err |= e;
        inv = first_failure(inv, i);
        if aerr == 0 {
            aerr = a;
        }
    }

    Ok((err, inv, aerr))
}

fn report<P: Spec>(
    tot: &Totals,
    g: &Graph<P::St>,
    start: Instant,
    status: Value,
    live: Option<(f64, f64, u64)>,
) -> Value {
    let secs = start.elapsed().as_secs_f64();
    let mut extra = json!({"liveness": {"states": g.states.len(), "edges": g.dst.len(), "checks": P::LIVE_CHECKS.len(), "fairness": P::LIVE_FAIR.len()}});
    if let Some((search_s, live_s, nodes)) = live {
        extra["liveness"]["search_s"] = json!(search_s);
        extra["liveness"]["check_s"] = json!(live_s);
        extra["liveness"]["product_nodes"] = json!(nodes);
    }

    let mut out = summary::<P>("cpu-liveness", tot, secs, extra);
    for (k, v) in status.as_object().expect("an object") {
        out[k] = v.clone();
    }

    out
}

struct CheckResult {
    nodes: usize,
    lasso: Option<(u64, u64)>,
}

/// The product of the graph with one tableau: nodes (state, tableau node) reachable from an
/// initial pair, each edge with the graph edge it follows
struct Product {
    st: Vec<u32>,
    q: Vec<u32>,
    dist: Vec<u32>,
    off: Vec<usize>,
    dst: Vec<u32>,
    edge: Vec<usize>,
}

fn build_product<St>(g: &Graph<St>, nodes: &[(bool, &[u32], &[u32])]) -> Result<Product> {
    let k = nodes.len();
    let n = g.states.len();
    let Some(cells) = n.checked_mul(k).filter(|&c| c < u32::MAX as usize) else {
        bail!("checker error: liveness product of {n} states and {k} tableau nodes is too large");
    };
    // the graph is already resident, so what is available now bounds the product's map
    within(memory_budget(), cells * 4, n)?;
    let mut map = vec![u32::MAX; cells];
    let mut p = Product {
        st: Vec::new(),
        q: Vec::new(),
        dist: Vec::new(),
        off: vec![0],
        dst: Vec::new(),
        edge: Vec::new(),
    };
    let state_ok = |q: usize, s: u32| nodes[q].1.iter().all(|&l| l & 2 != 0 || g.lit(l, s, 0));
    let add = |p: &mut Product, map: &mut Vec<u32>, s: u32, q: usize, d: u32| -> u32 {
        let c = s as usize * k + q;
        if map[c] == u32::MAX {
            map[c] = p.st.len() as u32;
            p.st.push(s);
            p.q.push(q as u32);
            p.dist.push(d);
        }

        map[c]
    };
    for &s in &g.init {
        for (q, node) in nodes.iter().enumerate() {
            if node.0 && state_ok(q, s) {
                add(&mut p, &mut map, s, q, 0);
            }
        }
    }

    let mut i = 0;
    while i < p.st.len() {
        let (s, q, d) = (p.st[i], p.q[i] as usize, p.dist[i]);
        let steps: Vec<u32> = nodes[q].1.iter().copied().filter(|l| l & 2 != 0).collect();
        for e in g.off[s as usize]..g.off[s as usize + 1] {
            if !steps.iter().all(|&l| g.lit(l, s, e)) {
                continue;
            }

            let t = g.dst[e];
            for &q2 in nodes[q].2 {
                if state_ok(q2 as usize, t) {
                    let id = add(&mut p, &mut map, t, q2 as usize, d + 1);
                    p.dst.push(id);
                    p.edge.push(e);
                }
            }
        }

        p.off.push(p.dst.len());
        i += 1;
    }

    Ok(p)
}

/// The strongly connected components of the nodes `members` whose label is `lbl`, through
/// edges between such nodes (Tarjan's algorithm without recursion)
fn sccs(
    p: &Product,
    members: &[u32],
    label: &[u32],
    lbl: u32,
    index: &mut [u32],
    low: &mut [u32],
    on: &mut [bool],
) -> Vec<Vec<u32>> {
    let mut comps = Vec::new();
    let mut counter = 0u32;
    let mut stack: Vec<u32> = Vec::new();
    let mut call: Vec<(u32, usize)> = Vec::new();
    for &root in members {
        if index[root as usize] != u32::MAX {
            continue;
        }

        index[root as usize] = counter;
        low[root as usize] = counter;
        counter += 1;
        stack.push(root);
        on[root as usize] = true;
        call.push((root, p.off[root as usize]));
        while let Some(&mut (v, ref mut ei)) = call.last_mut() {
            if *ei < p.off[v as usize + 1] {
                let w = p.dst[*ei];
                *ei += 1;
                if label[w as usize] != lbl {
                    continue;
                }

                if index[w as usize] == u32::MAX {
                    index[w as usize] = counter;
                    low[w as usize] = counter;
                    counter += 1;
                    stack.push(w);
                    on[w as usize] = true;
                    call.push((w, p.off[w as usize]));
                } else if on[w as usize] {
                    low[v as usize] = low[v as usize].min(index[w as usize]);
                }
            } else {
                call.pop();
                if let Some(&(u, _)) = call.last() {
                    low[u as usize] = low[u as usize].min(low[v as usize]);
                }

                if low[v as usize] == index[v as usize] {
                    let mut comp = Vec::new();
                    loop {
                        let w = stack.pop().expect("v is on the stack");
                        on[w as usize] = false;
                        comp.push(w);
                        if w == v {
                            break;
                        }
                    }

                    comps.push(comp);
                }
            }
        }
    }

    for &m in members {
        index[m as usize] = u32::MAX;
    }

    comps
}

/// What a cycle through a component must pass: a node, an edge, or either
enum Need<'a> {
    Node(&'a dyn Fn(u32) -> bool),
    NodeOrEdge(&'a dyn Fn(u32) -> bool, &'a dyn Fn(usize) -> bool),
    Edge(&'a dyn Fn(usize) -> bool),
}

/// Searches one check's product for a fair accepting cycle; returns the lasso's stem and cycle
/// lengths in steps when there is one
fn check_one<P: Spec>(g: &Graph<P::St>, c: &crate::generated::LiveCheck) -> Result<CheckResult> {
    let (_, nodes, accept) = *c;
    let p = build_product(g, nodes)?;
    let m = p.st.len();
    if m == 0 {
        return Ok(CheckResult {
            nodes: 0,
            lasso: None,
        });
    }

    let in_accept: Vec<Vec<bool>> = accept
        .iter()
        .map(|set| {
            let mut v = vec![false; nodes.len()];
            for &q in *set {
                v[q as usize] = true;
            }

            v
        })
        .collect();
    let mut label = vec![0u32; m];
    let mut next_label = 1u32;
    let (mut index, mut low, mut on) = (vec![u32::MAX; m], vec![0u32; m], vec![false; m]);
    let mut work: Vec<Vec<u32>> = vec![(0..m as u32).collect()];
    while let Some(set) = work.pop() {
        let lbl = next_label;
        next_label += 1;
        for &v in &set {
            label[v as usize] = lbl;
        }

        let comps = sccs(&p, &set, &label, lbl, &mut index, &mut low, &mut on);
        let mut labels = Vec::with_capacity(comps.len());
        for comp in &comps {
            let l = next_label;
            next_label += 1;
            for &v in comp {
                label[v as usize] = l;
            }

            labels.push(l);
        }

        'comp: for (comp, &cl) in comps.iter().zip(&labels) {
            let (pr, lab) = (&p, &label);
            let internal = |v: u32| {
                (pr.off[v as usize]..pr.off[v as usize + 1])
                    .filter(move |&i| lab[pr.dst[i] as usize] == cl)
            };
            if comp.len() == 1 && internal(comp[0]).next().is_none() {
                continue;
            }

            for acc in &in_accept {
                if !comp.iter().any(|&v| acc[p.q[v as usize] as usize]) {
                    continue 'comp;
                }
            }

            let mut prune = Vec::new();
            for &(strong, en, step) in P::LIVE_FAIR {
                let taken = comp
                    .iter()
                    .any(|&v| internal(v).any(|i| g.step_bit(p.edge[i], step)));
                if taken {
                    continue;
                }

                if strong {
                    if comp.iter().any(|&v| g.state_bit(p.st[v as usize], en)) {
                        prune.push(en);
                    }
                } else if comp.iter().all(|&v| g.state_bit(p.st[v as usize], en)) {
                    // weak fairness fails on every cycle inside this component
                    continue 'comp;
                }
            }

            if prune.is_empty() {
                let lasso = lasso::<P>(g, &p, comp, cl, &label, &in_accept);
                return Ok(CheckResult {
                    nodes: m,
                    lasso: Some(lasso),
                });
            }

            let rest: Vec<u32> = comp
                .iter()
                .copied()
                .filter(|&v| !prune.iter().any(|&en| g.state_bit(p.st[v as usize], en)))
                .collect();
            if !rest.is_empty() {
                work.push(rest);
            }
        }
    }

    Ok(CheckResult {
        nodes: m,
        lasso: None,
    })
}

/// The stem and cycle lengths of a lasso through component `comp` (label `cl`): the shortest
/// path from an initial pair into it, then a cycle from there through a node of every
/// acceptance set and a witness of every fairness constraint
fn lasso<P: Spec>(
    g: &Graph<P::St>,
    p: &Product,
    comp: &[u32],
    cl: u32,
    label: &[u32],
    in_accept: &[Vec<bool>],
) -> (u64, u64) {
    let start = *comp
        .iter()
        .min_by_key(|&&v| (p.dist[v as usize], v))
        .expect("a nonempty component");
    let stem = u64::from(p.dist[start as usize]);
    let accs: Vec<Box<dyn Fn(u32) -> bool + '_>> = in_accept
        .iter()
        .map(|acc| {
            Box::new(move |v: u32| acc[p.q[v as usize] as usize]) as Box<dyn Fn(u32) -> bool>
        })
        .collect();
    let mut node_preds: Vec<Box<dyn Fn(u32) -> bool + '_>> = Vec::new();
    let mut edge_preds: Vec<Box<dyn Fn(usize) -> bool + '_>> = Vec::new();
    let mut kinds: Vec<(Option<usize>, Option<usize>)> = Vec::new();
    for &(strong, en, step) in P::LIVE_FAIR {
        let taken = move |i: usize| g.step_bit(p.edge[i], step);
        let has_taken = comp.iter().any(|&v| {
            (p.off[v as usize]..p.off[v as usize + 1])
                .any(|i| label[p.dst[i] as usize] == cl && taken(i))
        });
        edge_preds.push(Box::new(taken));
        if has_taken {
            kinds.push((None, Some(edge_preds.len() - 1)));
        } else if !strong {
            node_preds.push(Box::new(move |v: u32| !g.state_bit(p.st[v as usize], en)));
            kinds.push((Some(node_preds.len() - 1), None));
        }
    }

    let mut needs: Vec<Need> = accs.iter().map(|f| Need::Node(&**f)).collect();
    for (n, e) in &kinds {
        needs.push(match (n, e) {
            (Some(n), None) => Need::Node(&*node_preds[*n]),
            (None, Some(e)) => Need::Edge(&*edge_preds[*e]),
            (Some(n), Some(e)) => Need::NodeOrEdge(&*node_preds[*n], &*edge_preds[*e]),
            (None, None) => unreachable!(),
        });
    }

    // walk to each need in turn, then back to the start, inside the component
    let mut cur = start;
    let mut len = 0u64;
    for need in &needs {
        let (d, at) = seek(p, label, cl, cur, need);
        len += d;
        cur = at;
    }

    if cur == start && len == 0 {
        // any internal edge, then back
        let (d, at) = seek(p, label, cl, cur, &Need::Edge(&|_| true));
        len += d;
        cur = at;
    }

    let (d, _) = seek(p, label, cl, cur, &Need::Node(&|v| v == start));
    (stem, len + d)
}

/// Breadth-first from `from` inside the component labeled `cl` to the nearest node meeting
/// `need`, or across the nearest edge meeting it; returns the steps taken and where it ends
fn seek(p: &Product, label: &[u32], cl: u32, from: u32, need: &Need) -> (u64, u32) {
    let mut dist: HashMap<u32, u64> = HashMap::new();
    let mut queue = VecDeque::from([from]);
    dist.insert(from, 0);
    while let Some(v) = queue.pop_front() {
        let d = dist[&v];
        let node_ok = match need {
            Need::Node(f) | Need::NodeOrEdge(f, _) => f(v),
            Need::Edge(_) => false,
        };
        if node_ok {
            return (d, v);
        }

        let lo = p.off[v as usize];
        for (i, &w) in (lo..).zip(&p.dst[lo..p.off[v as usize + 1]]) {
            if label[w as usize] != cl {
                continue;
            }

            let edge_ok = match need {
                Need::Edge(f) | Need::NodeOrEdge(_, f) => f(i),
                Need::Node(_) => false,
            };
            if edge_ok {
                return (d + 1, w);
            }

            if let std::collections::hash_map::Entry::Vacant(e) = dist.entry(w) {
                e.insert(d + 1);
                queue.push_back(w);
            }
        }
    }

    unreachable!("a strongly connected component reaches every need it was found to meet")
}

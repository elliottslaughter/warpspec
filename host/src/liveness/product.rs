//! One liveness check over the recorded graph: the product of the graph with the check's
//! tableau, its strongly connected components, and a lasso through a fair accepting one
//!
//! The product is not stored. Its nodes are the (state, tableau node) pairs an initial pair
//! reaches, numbered in that order, which a bitmask per state and a running count give; a
//! node's successors are found again from the graph's edges whenever a search needs them, in
//! the order the graph lists its edges, then the tableau its successors. Every search below
//! takes successors in that order, so the lasso is the one a stored product would give.
//! Components come from Pearce's space-efficient variant of Tarjan's algorithm, one index
//! word and one bit per node, and each is judged as it is found

use color_eyre::eyre::{Result, bail};

use super::store::{Arr, Column, Mem, SpillDeque, SpillQueue, SpillStack, bit, clear_bit, set_bit};
use crate::generated::LiveCheck;

/// The recorded graph as the checks read it: state `s`'s successors are
/// `dst[off[s]..off[s + 1]]`, with `ebw` bytes of step atom bits per edge in `eb` and `sbw`
/// bytes of state atom bits per state in `sb`
pub(super) struct Graph<'a> {
    pub off: &'a [u64],
    pub dst: &'a [u32],
    pub eb: &'a [u8],
    pub ebw: usize,
    pub sb: &'a [u8],
    pub sbw: usize,
    pub init: &'a [u32],
}

impl Graph<'_> {
    pub fn states(&self) -> usize {
        self.off.len() - 1
    }

    #[inline]
    pub fn state_bit(&self, s: u32, atom: u32) -> bool {
        self.sb[s as usize * self.sbw + atom as usize / 8] >> (atom % 8) & 1 != 0
    }

    #[inline]
    pub fn step_bit(&self, e: usize, atom: u32) -> bool {
        self.eb[e * self.ebw + atom as usize / 8] >> (atom % 8) & 1 != 0
    }

    #[inline]
    fn edges(&self, s: u32) -> std::ops::Range<usize> {
        self.off[s as usize] as usize..self.off[s as usize + 1] as usize
    }
}

/// A tableau node: (initial, literals, successors), a literal `atom << 2 | step << 1 |
/// positive`
type TNode = (bool, &'static [u32], &'static [u32]);

/// A tableau node's literals of one kind: the atoms' bits it reads and the values they need,
/// over a state's or step's packed atom bytes when they fit a word, else the literals
enum Lits {
    Word { mask: u64, want: u64 },
    Wide(Vec<u32>),
}

impl Lits {
    fn new(lits: impl Iterator<Item = u32>, bytes: usize) -> Self {
        let lits: Vec<u32> = lits.collect();
        if bytes > 8 {
            return Lits::Wide(lits);
        }
        let (mut mask, mut want) = (0u64, 0u64);
        for l in lits {
            mask |= 1 << (l >> 2);
            want |= u64::from(l & 1) << (l >> 2);
        }
        Lits::Word { mask, want }
    }

    /// Whether the atom bytes at `at` in `bits` meet the literals; `bit` reads one atom
    #[inline]
    fn hold(&self, bits: &[u8], at: usize, bytes: usize, bit: impl Fn(u32) -> bool) -> bool {
        match self {
            Lits::Word { mask, want } => {
                if *mask == 0 {
                    return true;
                }
                let mut b = [0u8; 8];
                b[..bytes].copy_from_slice(&bits[at..at + bytes]);
                u64::from_le_bytes(b) & mask == *want
            }
            Lits::Wide(lits) => lits.iter().all(|&l| bit(l >> 2) == (l & 1 != 0)),
        }
    }
}

/// The most product nodes a check takes: Pearce's indices and component numbers share a word
const MAX_NODES: u64 = 1 << 31;

/// The product of the graph with one tableau, its nodes numbered by (state, tableau node)
struct Product<'a> {
    g: &'a Graph<'a>,
    nodes: &'static [TNode],
    /// Each tableau node's state literals and step literals
    state_lits: Vec<Lits>,
    step_lits: Vec<Lits>,
    /// Words of tableau-node bits per state
    kw: usize,
    /// The tableau nodes each state pairs with in the product
    mask: Arr<u64>,
    /// The first node of each state's pairs, and the count after the last state
    base: Arr<u32>,
    /// Each node's state and tableau node
    st: Arr<u32>,
    q: Arr<u16>,
    /// The bytes the graph, the per-state arrays and the per-node arrays take in memory
    /// besides what a lasso's searches add
    held: u64,
}

/// Where a search is in a node's successors: at graph edge `e`, whose step literals hold,
/// before the tableau's `j`th successor
#[derive(Clone, Copy)]
struct Cur {
    e: u64,
    j: u32,
}

impl Product<'_> {
    fn len(&self) -> usize {
        self.st.len()
    }

    #[inline]
    fn state_ok(&self, q: usize, s: u32) -> bool {
        let g = self.g;
        self.state_lits[q].hold(g.sb, s as usize * g.sbw, g.sbw, |a| g.state_bit(s, a))
    }

    #[inline]
    fn step_ok(&self, q: usize, e: usize) -> bool {
        let g = self.g;
        self.step_lits[q].hold(g.eb, e * g.ebw, g.ebw, |a| g.step_bit(e, a))
    }

    /// The node of the pair (t, q2), which the product holds
    #[inline]
    fn id(&self, t: u32, q2: u32) -> u32 {
        self.held(t, q2).expect("a pair the product holds")
    }

    /// The node of the pair (t, q2), or None when the product does not hold it
    #[inline]
    fn held(&self, t: u32, q2: u32) -> Option<u32> {
        let w = &self.mask[t as usize * self.kw..(t as usize + 1) * self.kw];
        let (word, b) = (q2 as usize / 64, q2 % 64);
        if w[word] >> b & 1 == 0 {
            return None;
        }
        let below = (w[word] & ((1u64 << b) - 1)).count_ones() + w[..word].iter().map(|x| x.count_ones()).sum::<u32>();
        Some(self.base[t as usize] + below)
    }

    /// The first edge of state `s` whose step literals node `q` has hold
    #[inline]
    fn first(&self, s: u32, q: usize) -> Cur {
        let r = self.g.edges(s);
        let mut e = r.start;
        while e < r.end && !self.step_ok(q, e) {
            e += 1;
        }
        Cur { e: e as u64, j: 0 }
    }

    /// The next product edge out of the node (s, q) from `c`: its target, the graph edge it
    /// follows and the target's state. (s, q) is a node, so a step to it whose step literals
    /// hold reaches each (t, q2) whose state literals hold, and the product holds exactly
    /// those: the mask answers for the literals
    #[inline]
    fn next(&self, s: u32, q: usize, c: &mut Cur) -> Option<(u32, usize, u32)> {
        let end = self.g.off[s as usize + 1];
        let succ = self.nodes[q].2;
        while c.e < end {
            let e = c.e as usize;
            let t = self.g.dst[e];
            while (c.j as usize) < succ.len() {
                let q2 = succ[c.j as usize];
                c.j += 1;
                if let Some(w) = self.held(t, q2) {
                    debug_assert!(self.state_ok(q2 as usize, t));
                    return Some((w, e, t));
                }
            }
            c.e += 1;
            c.j = 0;
            while c.e < end && !self.step_ok(q, c.e as usize) {
                c.e += 1;
            }
        }

        None
    }

    /// Calls `f` with each product edge out of `v`: (target, graph edge, target state)
    #[inline]
    fn each(&self, v: u32, mut f: impl FnMut(u32, usize, u32)) {
        let (s, q) = (self.st[v as usize], self.q[v as usize] as usize);
        let mut c = self.first(s, q);
        while let Some((w, e, t)) = self.next(s, q, &mut c) {
            f(w, e, t);
        }
    }

    /// The initial pairs' nodes, in the order of the initial states, then of the tableau
    fn inits(&self) -> Vec<u32> {
        let mut out = Vec::new();
        for &s in self.g.init {
            for (q, node) in self.nodes.iter().enumerate() {
                if node.0 && self.state_ok(q, s) {
                    out.push(self.id(s, q as u32));
                }
            }
        }
        out
    }
}

/// The product of `g` with the tableau `nodes`: the pairs an initial pair reaches
fn build<'a>(g: &'a Graph<'a>, nodes: &'static [TNode], graph_ram: u64, mem: &Mem) -> Result<Product<'a>> {
    let n = g.states();
    let k = nodes.len();
    if k > usize::from(u16::MAX) {
        bail!("checker error: a liveness tableau of {k} nodes is too large");
    }
    let kw = k.div_ceil(64).max(1);
    // the masks and first nodes, beside the graph, spill when they would pass the budget
    let per_state = (n as u64 + 1) * (8 * kw as u64 + 4);
    if graph_ram + per_state > mem.budget {
        mem.start_spilling();
    }
    let split = |l: bool, bytes: usize| -> Vec<Lits> { nodes.iter().map(|node| Lits::new(node.1.iter().copied().filter(|x| (x & 2 != 0) == l), bytes)).collect() };
    let mut p = Product { g, nodes, state_lits: split(false, g.sbw), step_lits: split(true, g.ebw), kw, mask: mem.zeroed(n * kw)?, base: Arr::Ram(Vec::new()), st: Arr::Ram(Vec::new()), q: Arr::Ram(Vec::new()), held: 0 };

    // a breadth-first search over the pairs, each marked in its state's mask as reached
    let mut queue = SpillQueue::<u64>::new(mem);
    let pair = |s: u32, q: usize| (u64::from(s) << 16) | q as u64;
    for &s in g.init {
        for (q, node) in nodes.iter().enumerate() {
            let at = s as usize * kw * 64 + q;
            if node.0 && p.state_ok(q, s) && !bit(&p.mask, at) {
                set_bit(&mut p.mask, at);
                queue.push(pair(s, q), mem)?;
            }
        }
    }
    while let Some(x) = queue.pop()? {
        let (s, q) = ((x >> 16) as u32, (x & 0xffff) as usize);
        for e in g.edges(s) {
            if !p.step_ok(q, e) {
                continue;
            }

            let t = g.dst[e];
            for &q2 in nodes[q].2 {
                let at = t as usize * kw * 64 + q2 as usize;
                if p.state_ok(q2 as usize, t) && !bit(&p.mask, at) {
                    set_bit(&mut p.mask, at);
                    queue.push(pair(t, q2 as usize), mem)?;
                }
            }
        }
    }
    drop(queue);

    let mut base = mem.zeroed::<u32>(n + 1)?;
    let mut m = 0u64;
    for s in 0..n {
        base[s] = m as u32;
        m += p.mask[s * kw..(s + 1) * kw].iter().map(|w| u64::from(w.count_ones())).sum::<u64>();
        if m >= MAX_NODES {
            bail!("checker error: the liveness product of {n} states and {k} tableau nodes has over {MAX_NODES} nodes");
        }
    }
    base[n] = m as u32;
    // the nodes' states, tableau nodes, labels, indices and bits, and a stem's distances and
    // predecessors
    if graph_ram + per_state + m * 26 > mem.budget {
        mem.start_spilling();
    }
    let (mut st, mut qa) = (mem.zeroed::<u32>(m as usize)?, mem.zeroed::<u16>(m as usize)?);
    let mut v = 0;
    for s in 0..n {
        for (wi, &w) in p.mask[s * kw..(s + 1) * kw].iter().enumerate() {
            let mut w = w;
            while w != 0 {
                st[v] = s as u32;
                qa[v] = (wi * 64 + w.trailing_zeros() as usize) as u16;
                v += 1;
                w &= w - 1;
            }
        }
    }
    (p.base, p.st, p.q) = (base, st, qa);
    p.held = graph_ram + per_state + m * 26;
    Ok(p)
}

/// Calls its argument on each node a pass starts from
type Roots<'a> = dyn FnMut(&mut dyn FnMut(u32) -> Result<()>) -> Result<()> + 'a;

pub(super) struct Outcome {
    pub nodes: usize,
    /// The graph states of a counterexample's stem and cycle
    pub lasso: Option<(Vec<u32>, Vec<u32>)>,
}

/// The components' search: Pearce's index per node, its root bit, each node's label and the
/// nodes of fair accepting components. A pass searches the nodes whose label is its own; a
/// component with a cycle takes a label of its own, and one that strong fairness prunes goes
/// on `work` without the pruned nodes, for a pass of its own
struct Scc {
    label: Arr<u32>,
    rindex: Arr<u32>,
    root: Arr<u64>,
    found: Arr<u64>,
    next_label: u32,
    found_any: bool,
}

/// What a component must meet: the tableau's acceptance sets, by tableau node, and the
/// SPECIFICATION's fairness, (strong, ENABLED <<A>>_v state atom, <<A>>_v step atom)
struct Rules<'a> {
    accept: Vec<Vec<bool>>,
    fair: &'a [(bool, u32, u32)],
}

impl Scc {
    fn fresh_label(&mut self) -> Result<u32> {
        let l = self.next_label;
        if l == u32::MAX {
            bail!("checker error: the liveness check ran out of component labels");
        }
        self.next_label += 1;
        Ok(l)
    }

    /// One pass over the nodes labeled `lbl`, starting from each of `roots` not yet reached
    fn pass(&mut self, p: &Product, roots: &mut Roots<'_>, lbl: u32, rules: &Rules, work: &mut SpillStack<u32>, mem: &Mem) -> Result<()> {
        // a frame is [node | next tableau successor << 32 | a step to itself seen << 63,
        // graph edge]
        let mut frames = SpillStack::<[u64; 2]>::new(mem);
        let mut stack = SpillStack::<u32>::new(mem);
        let mut members = Column::<u32>::new();
        // indices count up from 1 and component numbers down from u32::MAX, so a finished
        // node's number is above any index in use
        let mut index = 1u32;
        let mut comp = u32::MAX;
        roots(&mut |r| {
            if self.rindex[r as usize] != 0 {
                return Ok(());
            }

            self.begin(p, r, &mut index, &mut frames, mem)?;
            while let Some(top) = frames.last_mut()? {
                let v = top[0] as u32;
                let mut looped = top[0] >> 63 != 0;
                let mut cur = Cur { e: top[1], j: (top[0] >> 32) as u32 & 0x7fff_ffff };
                let (s, q) = (p.st[v as usize], p.q[v as usize] as usize);
                let mut next = None;
                while let Some((w, _, _)) = p.next(s, q, &mut cur) {
                    if self.label[w as usize] == lbl {
                        looped |= w == v;
                        next = Some(w);
                        break;
                    }
                }
                *top = [u64::from(v) | u64::from(cur.j) << 32 | u64::from(looped) << 63, cur.e];
                match next {
                    Some(w) if self.rindex[w as usize] == 0 => self.begin(p, w, &mut index, &mut frames, mem)?,
                    Some(w) => self.finish_edge(v, w),
                    None => {
                        let looped = frames.pop()?.is_some_and(|f| f[0] >> 63 != 0);
                        if bit(&self.root, v as usize) {
                            // v is its component's root: the component is v and the nodes
                            // above it on the stack
                            index -= 1;
                            members.clear();
                            members.push(v);
                            while let Some(w) = stack.last()? {
                                if self.rindex[v as usize] > self.rindex[w as usize] {
                                    break;
                                }
                                stack.pop()?;
                                self.rindex[w as usize] = comp;
                                index -= 1;
                                members.push(w);
                                members.flush_if_full(mem)?;
                            }
                            self.rindex[v as usize] = comp;
                            comp -= 1;
                            self.component(p, &members, looped, rules, work, mem)?;
                        } else {
                            stack.push(v, mem)?;
                        }
                        if let Some(parent) = frames.last()? {
                            self.finish_edge(parent[0] as u32, v);
                        }
                    }
                }
            }

            Ok(())
        })
    }

    fn begin(&mut self, p: &Product, v: u32, index: &mut u32, frames: &mut SpillStack<[u64; 2]>, mem: &Mem) -> Result<()> {
        self.rindex[v as usize] = *index;
        *index += 1;
        set_bit(&mut self.root, v as usize);
        let c = p.first(p.st[v as usize], p.q[v as usize] as usize);
        frames.push([u64::from(v), c.e], mem)
    }

    #[inline]
    fn finish_edge(&mut self, v: u32, w: u32) {
        if self.rindex[w as usize] < self.rindex[v as usize] {
            self.rindex[v as usize] = self.rindex[w as usize];
            clear_bit(&mut self.root, v as usize);
        }
    }

    /// Judges the component `members` the pass just found; `looped` is whether its root
    /// steps to itself
    fn component(&mut self, p: &Product, members: &Column<u32>, looped: bool, rules: &Rules, work: &mut SpillStack<u32>, mem: &Mem) -> Result<()> {
        // a lone node has a cycle only through a step to itself
        if members.len() == 1 && !looped {
            return Ok(());
        }

        let cl = self.fresh_label()?;
        each_member(members, &mut |u| {
            self.label[u as usize] = cl;
            Ok(())
        })?;
        let nf = rules.fair.len();
        let mut acc = vec![false; rules.accept.len()];
        let (mut en_any, mut en_all) = (vec![false; nf], vec![true; nf]);
        each_member(members, &mut |u| {
            let (s, q) = (p.st[u as usize], p.q[u as usize] as usize);
            for (a, set) in acc.iter_mut().zip(&rules.accept) {
                *a |= set[q];
            }
            for (f, &(_, en, _)) in rules.fair.iter().enumerate() {
                let b = p.g.state_bit(s, en);
                en_any[f] |= b;
                en_all[f] &= b;
            }
            Ok(())
        })?;
        if !acc.iter().all(|&a| a) {
            return Ok(());
        }

        // whether the component takes an action matters only for a weak constraint enabled
        // everywhere in it or a strong one enabled somewhere; the sweep over its edges stops
        // once each of those is taken
        let mut taken: Vec<bool> = rules.fair.iter().enumerate().map(|(f, &(strong, _, _))| if strong { !en_any[f] } else { !en_all[f] }).collect();
        let mut open = taken.iter().filter(|&&t| !t).count();
        if open > 0 {
            each_member(members, &mut |u| {
                if open == 0 {
                    return Ok(());
                }
                p.each(u, |w, e, _| {
                    if open > 0 && self.label[w as usize] == cl {
                        for (f, &(_, _, step)) in rules.fair.iter().enumerate() {
                            if !taken[f] && p.g.step_bit(e, step) {
                                taken[f] = true;
                                open -= 1;
                            }
                        }
                    }
                });
                Ok(())
            })?;
        }

        let mut prune = Vec::new();
        for (f, &(strong, en, _)) in rules.fair.iter().enumerate() {
            if taken[f] {
                continue;
            }

            if strong {
                if en_any[f] {
                    prune.push(en);
                }
            } else if en_all[f] {
                // weak fairness fails on every cycle inside this component
                return Ok(());
            }
        }

        if prune.is_empty() {
            self.found_any = true;
            return each_member(members, &mut |u| {
                set_bit(&mut self.found, u as usize);
                Ok(())
            });
        }

        // strong fairness holds on a cycle that avoids the states where its action is
        // enabled, so what remains without them is searched again
        let mut rest = 0u32;
        each_member(members, &mut |u| {
            if !prune.iter().any(|&en| p.g.state_bit(p.st[u as usize], en)) {
                work.push(u, mem)?;
                rest += 1;
            }
            Ok(())
        })?;
        if rest > 0 {
            work.push(rest, mem)?;
        }

        Ok(())
    }
}

/// Calls `f` with each element of `c`, a chunk at a time
fn each_member(c: &Column<u32>, f: &mut dyn FnMut(u32) -> Result<()>) -> Result<()> {
    const CHUNK: usize = 1 << 16;
    let mut a = 0;
    while a < c.len() {
        let b = (a + CHUNK).min(c.len());
        for &u in c.range(a, b)?.iter() {
            f(u)?;
        }
        a = b;
    }

    Ok(())
}

/// What a cycle through a component must pass: a node, an edge, or either
enum Need<'a> {
    Node(&'a dyn Fn(u32) -> bool),
    NodeOrEdge(&'a dyn Fn(u32) -> bool, &'a dyn Fn(usize) -> bool),
    Edge(&'a dyn Fn(usize) -> bool),
}

/// The most memory one check can take besides the graph's, its product as large as every
/// pair: per state a mask and first node, per node its state, tableau node, label, index and
/// bits, a stem's distances and predecessors, and the search's stacks at their deepest, and
/// per product edge, at most a graph edge for each tableau successor, its source in a
/// lasso's reversed edges
fn worst_bytes(g: &Graph, c: &LiveCheck) -> u64 {
    let (n, k) = (g.states() as u64, c.1.len() as u64);
    let succ: u64 = c.1.iter().map(|t| t.2.len() as u64).sum();
    (n + 1) * (8 * k.div_ceil(64).max(1) + 4) + n * k * 64 + 4 * g.dst.len() as u64 * succ
}

/// How many checks, up to `threads`, can run at once with each one's worst case in `room`
fn workers(g: &Graph, checks: &[LiveCheck], room: u64, threads: usize) -> usize {
    let worst = checks.iter().map(|c| worst_bytes(g, c)).max().unwrap_or(1).max(1);
    usize::try_from(room / worst).unwrap_or(usize::MAX).clamp(1, threads.min(checks.len()).max(1))
}

/// Runs `checks` over `g` in order, on as many workers, up to `threads`, as leave every
/// check's worst case within the budget beside the graph's `graph_ram`: one when the pass
/// has spilled. Returns each check's outcome up to the first that fails or errs, which
/// later ones then stop for, so the outcomes are the ones a run of one check after another
/// gives, and the number of workers
pub(super) fn check_all(g: &Graph, checks: &[LiveCheck], fair: &[(bool, u32, u32)], graph_ram: u64, threads: usize, mem: &Mem) -> (Vec<Result<Outcome>>, usize) {
    let room = mem.budget.saturating_sub(graph_ram);
    let workers = if mem.spilling() { 1 } else { workers(g, checks, room, threads) };
    let decided = |r: &Result<Outcome>| r.as_ref().map_or(true, |o| o.lasso.is_some());
    if workers == 1 {
        let mut out = Vec::new();
        for c in checks {
            let r = check(g, c, fair, graph_ram, mem);
            let stop = decided(&r);
            out.push(r);
            if stop {
                break;
            }
        }
        return (out, 1);
    }

    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let plan = mem.plan(graph_ram + room / workers as u64);
    let (next, first_decided) = (AtomicUsize::new(0), AtomicUsize::new(usize::MAX));
    let slots: Mutex<Vec<Option<Result<Outcome>>>> = Mutex::new((0..checks.len()).map(|_| None).collect());
    let tallies: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let wmem = Mem::from_plan(&plan);
                    loop {
                        // checks go out in order, so every one before the first decided runs
                        let k = next.fetch_add(1, Ordering::Relaxed);
                        if k >= checks.len() || k > first_decided.load(Ordering::Relaxed) {
                            break;
                        }
                        let r = check(g, &checks[k], fair, graph_ram, &wmem);
                        if decided(&r) {
                            first_decided.fetch_min(k, Ordering::Relaxed);
                        }
                        slots.lock().unwrap_or_else(|e| e.into_inner())[k] = Some(r);
                    }
                    wmem.tally()
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("a check worker panicked")).collect()
    });
    for t in tallies {
        mem.absorb(t);
    }
    let mut out = Vec::new();
    for r in slots.into_inner().unwrap_or_else(|e| e.into_inner()) {
        let Some(r) = r else { break };
        let stop = decided(&r);
        out.push(r);
        if stop {
            break;
        }
    }
    (out, workers)
}

/// Searches one check's product for a fair accepting cycle; returns the lasso's stem and cycle
/// as graph states when there is one;
/// `graph_ram` is the bytes of the graph in memory, not in files
pub(super) fn check(g: &Graph, c: &LiveCheck, fair: &[(bool, u32, u32)], graph_ram: u64, mem: &Mem) -> Result<Outcome> {
    let (_, nodes, accept) = *c;
    let p = build(g, nodes, graph_ram, mem)?;
    let m = p.len();
    if m == 0 {
        return Ok(Outcome { nodes: 0, lasso: None });
    }

    let rules = Rules {
        accept: accept
            .iter()
            .map(|set| {
                let mut v = vec![false; nodes.len()];
                for &q in *set {
                    v[q as usize] = true;
                }
                v
            })
            .collect(),
        fair,
    };
    let words = m.div_ceil(64);
    let mut scc = Scc { label: mem.zeroed(m)?, rindex: mem.zeroed(m)?, root: mem.zeroed(words)?, found: mem.zeroed(words)?, next_label: 1, found_any: false };
    // the first pass searches every node, all labeled 0; each later one, a component strong
    // fairness pruned: its nodes, then their count, on `work`
    let mut work = SpillStack::<u32>::new(mem);
    scc.pass(
        &p,
        &mut |f| {
            for v in 0..m as u32 {
                f(v)?;
            }
            Ok(())
        },
        0,
        &rules,
        &mut work,
        mem,
    )?;
    while let Some(len) = work.pop()? {
        let lbl = scc.fresh_label()?;
        let mut set = Column::<u32>::new();
        for _ in 0..len {
            let v = work.pop()?.expect("a pruned component's nodes are under its count");
            scc.label[v as usize] = lbl;
            scc.rindex[v as usize] = 0;
            set.push(v);
            set.flush_if_full(mem)?;
        }
        scc.pass(&p, &mut |f| each_member(&set, f), lbl, &rules, &mut work, mem)?;
    }
    drop(work);
    if !scc.found_any {
        return Ok(Outcome { nodes: m, lasso: None });
    }

    // the stem: fewest behavior steps from an initial pair into any of the components
    let Scc { label, mut rindex, root, found, .. } = scc;
    drop(root);
    let (parent, start) = {
        let inits = p.inits();
        zero_one(&p, &inits, &found[..], mem)?
    };
    let start = start.expect("an initial pair reaches every node of the product");
    let mut stem = path_back(&parent, start);
    drop((parent, found));
    // the cycle starts at `start`
    stem.pop();
    let stem = stem.iter().map(|&v| p.st[v as usize]).collect();

    // the component's nodes in order, each with its place among them in `rindex`
    let cl = label[start as usize];
    let size = label.iter().filter(|&&l| l == cl).count();
    let mut comp = mem.zeroed::<u32>(size)?;
    let mut i = 0;
    for v in 0..m {
        if label[v] == cl {
            comp[i] = v as u32;
            rindex[v] = i as u32;
            i += 1;
        }
    }
    let k = Comp { label: &label[..], cl, nodes: &comp[..], local: &rindex[..] };
    let cycle = lasso(&p, &k, &rules, start, mem)?;
    Ok(Outcome { nodes: m, lasso: Some((stem, cycle)) })
}

/// A component: its label, its nodes in order and each node's place among them
struct Comp<'a> {
    label: &'a [u32],
    cl: u32,
    nodes: &'a [u32],
    local: &'a [u32],
}

impl Comp<'_> {
    #[inline]
    fn inside(&self, v: u32) -> bool {
        self.label[v as usize] == self.cl
    }

    #[inline]
    fn at(&self, v: u32) -> usize {
        self.local[v as usize] as usize
    }
}

/// Behavior steps a product edge from `s` to `t` takes: none for a stuttering step, which a
/// lasso drops, else one
#[inline]
fn cost(s: u32, t: u32) -> u32 {
    u32::from(s != t)
}

/// Breadth-first search from `sources` through product edges, counting behavior steps
/// (`cost`), until a node of a fair accepting component (`found`) is settled: each node's
/// predecessor plus 1 (0 for none) and that node. Nodes are settled in order of distance
fn zero_one(p: &Product, sources: &[u32], found: &[u64], mem: &Mem) -> Result<(Arr<u32>, Option<u32>)> {
    let m = p.len();
    // distances plus 1, 0 for not yet reached
    let (mut dist, mut parent, mut settled) = (mem.zeroed::<u32>(m)?, mem.zeroed::<u32>(m)?, mem.zeroed::<u64>(m.div_ceil(64))?);
    let mut queue = SpillDeque::<u32>::new(mem);
    for &s in sources {
        dist[s as usize] = 1;
        queue.push_back(s, mem)?;
    }

    while let Some(v) = queue.pop_front()? {
        if bit(&settled, v as usize) {
            continue;
        }
        set_bit(&mut settled, v as usize);
        if bit(found, v as usize) {
            return Ok((parent, Some(v)));
        }

        let sv = p.st[v as usize];
        let dv = dist[v as usize];
        let mut push = Ok(());
        p.each(v, |w, _, t| {
            let c = cost(sv, t);
            let d = dv + c;
            if push.is_ok() && (dist[w as usize] == 0 || d < dist[w as usize]) {
                dist[w as usize] = d;
                parent[w as usize] = v + 1;
                push = if c == 0 { queue.push_front(w, mem) } else { queue.push_back(w, mem) };
            }
        });
        push?;
    }

    Ok((parent, None))
}

/// The nodes on the recorded path to `v`, from where the search began through `v`, with
/// `parent` holding each node's predecessor plus 1 (0 for none) at `at(node)`
fn path_back_with(parent: &[u32], mut v: u32, at: impl Fn(u32) -> usize) -> Vec<u32> {
    let mut path = vec![v];
    while parent[at(v)] != 0 {
        v = parent[at(v)] - 1;
        path.push(v);
    }
    path.reverse();
    path
}

fn path_back(parent: &[u32], v: u32) -> Vec<u32> {
    path_back_with(parent, v, |v| v as usize)
}

/// The graph states of a lasso through component `k` entered at `start`: the cycle from there
/// through a node of every acceptance set and a witness of every fairness constraint, its last
/// state stepping back to its first. Each hop is a shortest one, and the last need is the one
/// that makes the way out to it and back to `start` shortest, so a cycle with at most one need
/// is a shortest such cycle through `start`
fn lasso(p: &Product, k: &Comp, rules: &Rules, start: u32, mem: &Mem) -> Result<Vec<u32>> {
    let accs: Vec<Box<dyn Fn(u32) -> bool + '_>> = rules.accept.iter().map(|acc| Box::new(move |v: u32| acc[p.q[v as usize] as usize]) as Box<dyn Fn(u32) -> bool>).collect();
    let mut node_preds: Vec<Box<dyn Fn(u32) -> bool + '_>> = Vec::new();
    let mut edge_preds: Vec<Box<dyn Fn(usize) -> bool + '_>> = Vec::new();
    let mut kinds: Vec<(Option<usize>, Option<usize>)> = Vec::new();
    for &(strong, en, step) in rules.fair {
        let taken = move |e: usize| p.g.step_bit(e, step);
        let mut has_taken = false;
        for &v in k.nodes {
            p.each(v, |w, e, _| has_taken |= k.inside(w) && taken(e));
            if has_taken {
                break;
            }
        }
        edge_preds.push(Box::new(taken));
        let edge = has_taken.then_some(edge_preds.len() - 1);
        // weak fairness also holds on a cycle through a state that disables the action,
        // which may be shorter than one taking it
        let node = (!strong).then(|| {
            node_preds.push(Box::new(move |v: u32| !p.g.state_bit(p.st[v as usize], en)));
            node_preds.len() - 1
        });
        if edge.is_some() || node.is_some() {
            kinds.push((node, edge));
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

    // walk to each need in turn, then back to the start, inside the component; the last
    // need is chosen with the way back in view, so the cycle closes as short as it can
    let back = steps_to(p, k, start, mem)?;
    let mut walk = vec![start];
    for (i, need) in needs.iter().enumerate() {
        let closing = (i + 1 == needs.len()).then_some(&back[..]);
        let from = *walk.last().expect("the walk starts at start");
        walk.extend(seek(p, k, from, need, closing, mem)?);
    }

    if walk.len() == 1 {
        // any internal edge, then back
        walk.extend(seek(p, k, start, &Need::Edge(&|_| true), Some(&back[..]), mem)?);
    }

    let from = *walk.last().expect("a nonempty walk");
    walk.extend(seek(p, k, from, &Need::Node(&|v| v == start), None, mem)?);
    // the walk ends where it began, which the cycle's last step returns to
    walk.pop();
    Ok(walk.iter().map(|&v| p.st[v as usize]).collect())
}

/// Behavior steps plus 1 from each node of component `k`, by its place, to `to`, through the
/// component's edges
fn steps_to(p: &Product, k: &Comp, to: u32, mem: &Mem) -> Result<Arr<u32>> {
    let len = k.nodes.len();
    // the component's edges reversed, by target; a step's cost depends only on its ends.
    // `off[w]` counts up to the end of w's sources, then back down to their start as they are
    // filled, so `off[w + 1]` is their end
    let mut off = mem.zeroed::<u64>(len + 1)?;
    for &v in k.nodes {
        p.each(v, |w, _, _| {
            if k.inside(w) {
                off[k.at(w)] += 1;
            }
        });
    }
    for i in 1..=len {
        off[i] += off[i - 1];
    }
    // the sources spill when they would pass the budget, where the resident set cannot be
    // read to tell
    if p.held + (len as u64 + 1) * 8 + off[len] * 4 > mem.budget {
        mem.start_spilling();
    }
    let mut src = mem.zeroed::<u32>(off[len] as usize)?;
    for &v in k.nodes {
        p.each(v, |w, _, _| {
            if k.inside(w) {
                let at = k.at(w);
                off[at] -= 1;
                src[off[at] as usize] = v;
            }
        });
    }

    let mut dist = mem.zeroed::<u32>(len)?;
    let mut settled = mem.zeroed::<u64>(len.div_ceil(64))?;
    dist[k.at(to)] = 1;
    let mut queue = SpillDeque::<u32>::new(mem);
    queue.push_back(to, mem)?;
    while let Some(w) = queue.pop_front()? {
        let wl = k.at(w);
        if bit(&settled, wl) {
            continue;
        }
        set_bit(&mut settled, wl);
        for i in off[wl] as usize..off[wl + 1] as usize {
            let v = src[i];
            let vl = k.at(v);
            let c = cost(p.st[w as usize], p.st[v as usize]);
            let d = dist[wl] + c;
            if dist[vl] == 0 || d < dist[vl] {
                dist[vl] = d;
                if c == 0 {
                    queue.push_front(v, mem)?;
                } else {
                    queue.push_back(v, mem)?;
                }
            }
        }
    }

    Ok(dist)
}

/// From `from` inside component `k`, the fewest behavior steps to a node meeting `need` or
/// across an edge meeting it; with `back`, the steps plus 1 from each node to where the cycle
/// closes (`steps_to`), the end that makes the way there and back shortest. Returns the nodes
/// stepped to, in order
fn seek(p: &Product, k: &Comp, from: u32, need: &Need, back: Option<&[u32]>, mem: &Mem) -> Result<Vec<u32>> {
    let rest = |v: u32| back.map_or(0, |b| b[k.at(v)].wrapping_sub(1));
    let len = k.nodes.len();
    // distances and predecessors plus 1 by place, 0 for none
    let (mut dist, mut parent, mut settled) = (mem.zeroed::<u32>(len)?, mem.zeroed::<u32>(len)?, mem.zeroed::<u64>(len.div_ceil(64))?);
    dist[k.at(from)] = 1;
    let mut queue = SpillDeque::<u32>::new(mem);
    queue.push_back(from, mem)?;
    // the best end so far: its steps there and back, the node, and the edge's target past it
    let mut best: Option<(u32, u32, Option<u32>)> = None;
    while let Some(v) = queue.pop_front()? {
        let vl = k.at(v);
        if bit(&settled, vl) {
            continue;
        }
        set_bit(&mut settled, vl);

        let dv = dist[vl] - 1;
        // nodes settle in order of distance, so nothing further can beat the best
        if best.is_some_and(|(b, _, _)| dv >= b) {
            break;
        }

        let node_ok = match need {
            Need::Node(f) | Need::NodeOrEdge(f, _) => f(v),
            Need::Edge(_) => false,
        };
        let score = dv.saturating_add(rest(v));
        if node_ok && best.is_none_or(|(b, _, _)| score < b) {
            best = Some((score, v, None));
        }

        let sv = p.st[v as usize];
        let mut push = Ok(());
        p.each(v, |w, e, t| {
            if !k.inside(w) || push.is_err() {
                return;
            }

            let c = cost(sv, t);
            let edge_ok = match need {
                Need::Edge(f) | Need::NodeOrEdge(_, f) => f(e),
                Need::Node(_) => false,
            };
            let score = (dv + c).saturating_add(rest(w));
            if edge_ok && best.is_none_or(|(b, _, _)| score < b) {
                best = Some((score, v, Some(w)));
            }

            let wl = k.at(w);
            if dist[wl] == 0 || dv + c + 1 < dist[wl] {
                dist[wl] = dv + c + 1;
                parent[wl] = v + 1;
                push = if c == 0 { queue.push_front(w, mem) } else { queue.push_back(w, mem) };
            }
        });
        push?;
    }

    let (_, v, past) = best.expect("a strongly connected component reaches every need it was found to meet");
    let mut path = path_back_with(&parent, v, |v| k.at(v));
    // the path starts at `from`, where the walk already is
    path.remove(0);
    path.extend(past);
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workers_leave_room_for_a_lassos_reversed_edges() {
        // 200 states, each with an edge to every state: 40,000 edges, so a lasso's reversed
        // product edges take 160,000 bytes, ten times the per-node arrays
        let n = 200u32;
        let off: Vec<u64> = (0..=u64::from(n)).map(|s| s * u64::from(n)).collect();
        let dst: Vec<u32> = (0..n).flat_map(|_| 0..n).collect();
        let g = Graph { off: &off, dst: &dst, eb: &[], ebw: 0, sb: &[], sbw: 0, init: &[0] };
        const NODES: &[TNode] = &[(true, &[], &[0])];
        let checks: Vec<LiveCheck> = vec![("P", NODES, &[]); 4];
        let worst = worst_bytes(&g, &checks[0]);
        assert_eq!(worst, 201 * 12 + 200 * 64 + 4 * 40_000);
        // room for four checks' nodes but not one more's edges runs them one at a time
        assert_eq!(workers(&g, &checks, 4 * 20_000, 4), 1);
        assert_eq!(workers(&g, &checks, 2 * worst, 4), 2);
        assert_eq!(workers(&g, &checks, 10 * worst, 4), 4);
    }
}

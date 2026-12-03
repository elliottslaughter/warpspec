//! Trace conformance (`gen-cpu-conform`, `warpspec conform`): whether a log of a real system's
//! states, full or partial, is a behavior of the spec
//!
//! The first observation is matched against Init's states (those the CONSTRAINT keeps), and
//! each later one against the states the previous observation's matches reach in one step of
//! Next, after up to `--hidden` unobserved steps, or in none (a stuttering step) unless
//! `--no-stutter`. A variable the observation leaves out matches any value, and an action it
//! names keeps only the steps that action takes. The matches, deduplicated by their words, are
//! the frontier the next observation starts from; each keeps the first path found to it, the
//! one with the fewest hidden steps
//!
//! Along the way the invariants hold of every matched state and of the hidden states on its
//! path, the initial-state PROPERTIES of the first observation's matches, and the `[][A]_v`
//! PROPERTIES of every step of Next on those paths. The first failure stops the run, as TLC
//! stops at its first violation; temporal PROPERTIES go unchecked, as no finite log violates
//! them
//!
//! A log no behavior explains stops at its first observation that no state matches, reporting
//! the states matched before it and the candidates nearest to it: Init's states for the first
//! observation, else the states the frontier reaches, ranked by how many observed variables
//! (and the action) they get wrong

pub mod observe;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;

use color_eyre::eyre::{Result, WrapErr, bail};
use serde_json::{Value, json};

use crate::generated::{GenArgs, InvFailure, OverflowAction, Spec, WithModel};
use crate::trace;
use observe::{Log, Observation, RawLog};

/// What `gen-cpu-conform` checks and reports
#[derive(clap::Args, Clone, Debug)]
pub struct ConformArgs {
    /// The log to check: one JSON object per line (see `observe`)
    #[arg(long, value_name = "PATH")]
    pub log: PathBuf,
    /// Unobserved steps of Next the system may take before each logged step
    #[arg(long, value_name = "N", default_value_t = 0)]
    pub hidden: u32,
    /// Require each observation after the first to be a step of Next: no stuttering step
    #[arg(long)]
    pub no_stutter: bool,
    /// Check neither the invariants nor the initial-state and `[][A]_v` PROPERTIES
    #[arg(long)]
    pub no_invariants: bool,
    /// The most spec states one observation may match, and one hidden step may reach
    #[arg(long, value_name = "N", default_value_t = 1 << 20, value_parser = clap::value_parser!(u64).range(1..))]
    pub max_frontier: u64,
    /// How many matched states and nearest candidates a mismatch reports
    #[arg(long, value_name = "N", default_value_t = 3)]
    pub nearest: usize,
}

/// Checks one model's conformance to a log, `run`
pub struct Conform<'a> {
    pub args: &'a GenArgs,
    pub conform: &'a ConformArgs,
}

impl WithModel for Conform<'_> {
    type Out = Result<Value>;

    fn run<P: Spec>(self) -> Result<Value> {
        run::<P>(self.args, self.conform)
    }
}

/// How a node's state was reached
#[derive(Clone, Copy, Debug)]
enum Via {
    Init,
    Stutter,
    Slot(u32),
}

/// A state on the path to a match: matched by the observation on `line`, or reached in a
/// hidden step when `line` is `None`
struct Node<St> {
    state: St,
    parent: Option<usize>,
    via: Via,
    line: Option<usize>,
}

/// A state a walk reached: a node already kept, or a hidden state the walk holds
#[derive(Clone, Copy, Debug)]
enum Ref {
    Node(usize),
    Tmp(usize),
}

/// A hidden state a walk reached, and the step that reached it
struct Tmp<St> {
    state: St,
    parent: Ref,
    slot: u32,
}

/// A failure along the log, and the node it fails at
struct Failed {
    node: usize,
    kind: &'static str,
    name: String,
}

/// What the run checks along the log
struct Checks {
    invariants: bool,
    init: &'static [(&'static str, u32)],
    action: &'static [(&'static str, u32)],
}

impl Checks {
    fn of<P: Spec>(args: &GenArgs, c: &ConformArgs) -> Self {
        let live = &P::meta().live;
        // the model has liveness tables only when `live.on`, so no atom is read without them
        let props = !c.no_invariants && !args.skip_liveness && live.on;
        Self {
            invariants: !c.no_invariants,
            init: if props { live.init } else { &[] },
            action: if props { live.action } else { &[] },
        }
    }
}

/// The words a state is deduplicated by: its own, as no fingerprint may merge two states a
/// log tells apart (a VIEW or a SYMMETRY does)
fn key<P: Spec>(s: &P::St) -> Vec<u64> {
    s.as_ref()[..P::words()].to_vec()
}

/// The indices into `o.vars` of the variables `s` disagrees with, all of them when `all`,
/// else at most the first
fn wrong<P: Spec>(o: &Observation, s: &P::St, all: bool) -> Result<Vec<usize>> {
    let mut out = Vec::new();
    for (i, v) in o.vars.iter().enumerate() {
        if !v.value.matches(&P::decode_var(s, v.var)?) {
            out.push(i);
            if !all {
                break;
            }
        }
    }
    Ok(out)
}

/// Whether the step `via` may take the system to observation `o`
fn allowed(o: &Observation, via: Via) -> bool {
    match (&o.action, via) {
        (None, _) => true,
        (Some(a), Via::Slot(k)) => a.allows(k),
        (Some(_), _) => false,
    }
}

fn slot_name<P: Spec>(k: u32) -> &'static str {
    P::meta().slot_names.get(k as usize).copied().unwrap_or("Next")
}

/// The action `via` names, and the call with its constant arguments where it has them
fn via_names<P: Spec>(via: Via) -> (&'static str, Option<&'static str>) {
    match via {
        Via::Init => ("Initial predicate", None),
        Via::Stutter => ("Stuttering", None),
        Via::Slot(k) => {
            let call = slot_name::<P>(k);
            (trace::op_name(call), call.contains('(').then_some(call))
        }
    }
}

fn state_json<P: Spec>(s: &P::St) -> Result<Value> {
    let (vars, tla) = trace::vars_json::<P>(s)?;
    Ok(json!({"vars": vars, "tla": tla}))
}

/// A candidate for an observation no state matched, as the diagnosis ranks it
struct Candidate<St> {
    key: Vec<u64>,
    state: St,
    parent: Option<Ref>,
    via: Via,
    /// Indices into the observation's variables the state gets wrong
    diff: Vec<usize>,
    action_ok: bool,
}

impl<St> Candidate<St> {
    fn distance(&self) -> usize {
        self.diff.len() + usize::from(!self.action_ok)
    }

    /// How the diagnosis ranks it: by distance, then the observed action before another, and
    /// a step of Next before a stuttering step, which says less
    fn rank(&self) -> (usize, bool, bool) {
        (self.distance(), !self.action_ok, matches!(self.via, Via::Stutter))
    }
}

/// The `k` best candidates offered in order, by distance and then by order, each state once
struct Nearest<St> {
    k: usize,
    best: Vec<Candidate<St>>,
    /// The best rank each state was offered at, so a state shows once, at its best
    ranked: HashMap<Vec<u64>, (usize, bool, bool)>,
}

impl<St> Nearest<St> {
    fn new(k: usize) -> Self {
        Self { k, best: Vec::new(), ranked: HashMap::new() }
    }

    fn offer(&mut self, c: Candidate<St>) {
        let r = c.rank();
        if self.k == 0 || self.ranked.get(&c.key).is_some_and(|&seen| seen <= r) {
            return;
        }
        self.ranked.insert(c.key.clone(), r);
        self.best.retain(|b| b.key != c.key);
        // a later candidate goes after every earlier one ranked the same, so ties keep walk
        // order
        let at = self.best.iter().position(|b| b.rank() > r).unwrap_or(self.best.len());
        if at < self.k {
            self.best.insert(at, c);
            self.best.truncate(self.k);
        }
    }
}

/// What a walk offers each state it may step to: the state, the state it steps from and the
/// step
type Visit<'v, St> = dyn FnMut(&St, Ref, Via) -> Result<()> + 'v;

/// The candidates a diagnosis ranked, and the hidden states their paths take
struct Diagnosis<St> {
    best: Vec<Candidate<St>>,
    tmp: Vec<Tmp<St>>,
}

struct Engine<'a, P: Spec> {
    c: &'a ConformArgs,
    nodes: Vec<Node<P::St>>,
    checks: Checks,
    /// Successors computed
    explored: u64,
    frontier_max: usize,
    /// What the run could not check, for the report
    notes: Vec<String>,
}

impl<P: Spec> Engine<'_, P> {
    fn max(&self) -> usize {
        usize::try_from(self.c.max_frontier).unwrap_or(usize::MAX)
    }

    fn state(&self, r: Ref, tmp: &[Tmp<P::St>]) -> P::St {
        match r {
            Ref::Node(id) => self.nodes[id].state,
            Ref::Tmp(i) => tmp[i].state,
        }
    }

    /// Offers `visit` every state the frontier may step to for observation `o`: the frontier
    /// itself as stuttering steps, unless `--no-stutter`, then every successor within
    /// `--hidden` + 1 steps, nearest first. Returns the hidden states it reached
    fn walk(&mut self, frontier: &[usize], o: &Observation, visit: &mut Visit<'_, P::St>) -> Result<Vec<Tmp<P::St>>> {
        let hidden = self.c.hidden;
        let mut tmp: Vec<Tmp<P::St>> = Vec::new();
        if !self.c.no_stutter {
            for &id in frontier {
                visit(&self.nodes[id].state, Ref::Node(id), Via::Stutter)?;
            }
        }
        let mut seen: HashSet<Vec<u64>> = frontier.iter().map(|&id| key::<P>(&self.nodes[id].state)).collect();
        let mut layer: Vec<Ref> = frontier.iter().map(|&id| Ref::Node(id)).collect();
        let mut succ: Vec<(u32, P::St)> = Vec::new();
        for depth in 0..=hidden {
            let mut next = Vec::new();
            for r in layer {
                let s = self.state(r, &tmp);
                succ.clear();
                P::traced_successors(&s, &mut |k, t| succ.push((k, *t)));
                self.explored += succ.len() as u64;
                for &(k, t) in &succ {
                    visit(&t, r, Via::Slot(k))?;
                    if depth < hidden && seen.insert(key::<P>(&t)) {
                        tmp.push(Tmp { state: t, parent: r, slot: k });
                        next.push(Ref::Tmp(tmp.len() - 1));
                        if next.len() > self.max() {
                            bail!(
                                "more than --max-frontier {} states lie {} hidden step(s) past the states matched before log line {}; observe more variables, lower --hidden, or raise --max-frontier",
                                self.c.max_frontier,
                                depth + 1,
                                o.line
                            );
                        }
                    }
                }
            }
            layer = next;
        }
        Ok(tmp)
    }

    /// The node for `r`, keeping the hidden states on its path as nodes
    fn keep(&mut self, r: Ref, tmp: &[Tmp<P::St>], kept: &mut HashMap<usize, usize>) -> usize {
        match r {
            Ref::Node(id) => id,
            Ref::Tmp(i) => {
                if let Some(&id) = kept.get(&i) {
                    return id;
                }
                let parent = self.keep(tmp[i].parent, tmp, kept);
                self.nodes.push(Node { state: tmp[i].state, parent: Some(parent), via: Via::Slot(tmp[i].slot), line: None });
                let id = self.nodes.len() - 1;
                kept.insert(i, id);
                id
            }
        }
    }

    /// The states observation `o` matches from `frontier`, kept as nodes, and the length the
    /// nodes go back to once they are checked. Past that length are the other steps into the
    /// matches, each a node of its own whose path is the one through that step: a property of
    /// steps must hold on every step the log allows, not only on the path kept to each match
    fn advance(&mut self, frontier: &[usize], o: &Observation) -> Result<(Vec<usize>, usize)> {
        let max = self.max();
        // the other steps matter only to the checks of steps, and of the hidden states on them
        let others = !self.checks.action.is_empty() || (self.checks.invariants && self.c.hidden > 0);
        let mut found: Vec<(P::St, Ref, Via)> = Vec::new();
        let mut found_at: HashMap<Vec<u64>, usize> = HashMap::new();
        let mut extra: Vec<(usize, Ref, Via)> = Vec::new();
        let tmp = self.walk(frontier, o, &mut |t, r, via| {
            if !allowed(o, via) || !wrong::<P>(o, t, false)?.is_empty() {
                return Ok(());
            }
            match found_at.get(&key::<P>(t)) {
                // a stuttering step repeats a state already checked
                Some(&j) if others && !matches!(via, Via::Stutter) => extra.push((j, r, via)),
                Some(_) => {}
                None => {
                    found_at.insert(key::<P>(t), found.len());
                    found.push((*t, r, via));
                    if found.len() > max {
                        bail!("more than --max-frontier {max} spec states match log line {}; observe more variables, or raise --max-frontier", o.line);
                    }
                }
            }
            Ok(())
        })?;
        let mut kept = HashMap::new();
        let mut matched = Vec::with_capacity(found.len());
        for &(state, r, via) in &found {
            let parent = self.keep(r, &tmp, &mut kept);
            self.nodes.push(Node { state, parent: Some(parent), via, line: Some(o.line) });
            matched.push(self.nodes.len() - 1);
        }
        let keep_len = self.nodes.len();
        for (j, r, via) in extra {
            let parent = self.keep(r, &tmp, &mut kept);
            self.nodes.push(Node { state: found[j].0, parent: Some(parent), via, line: Some(o.line) });
        }
        Ok((matched, keep_len))
    }

    /// The first failure among the nodes from `first` on, which hold every state kept since
    /// the frontier: each after its parent, so the earliest failure on a path is found first
    fn check_from(&mut self, first: usize) -> Result<Option<Failed>> {
        let live = &P::meta().live;
        let mut state_bits = vec![0u64; live.state_atoms.div_ceil(64).max(1)];
        let mut step_bits = vec![0u64; live.step_atoms.div_ceil(64).max(1)];
        let holds = |bits: &[u64], atom: u32| bits[atom as usize / 64] >> (atom % 64) & 1 == 1;
        for id in first..self.nodes.len() {
            let n = &self.nodes[id];
            match (n.via, n.parent) {
                (Via::Init, _) if !self.checks.init.is_empty() => {
                    state_bits.fill(0);
                    // the state atoms are evaluated in order up to the first error, which may
                    // be an unchecked temporal property's: the atoms before it are known
                    let known = match P::live_state(&n.state, true, &mut state_bits) {
                        0 => u32::MAX,
                        f if self.checks.init.iter().any(|(_, a)| *a == f - 1) => {
                            return Ok(Some(Failed { node: id, kind: "property evaluation error", name: atom_property(self.checks.init, f - 1) }));
                        }
                        f => f - 1,
                    };
                    if let Some((p, _)) = self.checks.init.iter().find(|(_, a)| *a < known && !holds(&state_bits, *a)) {
                        return Ok(Some(Failed { node: id, kind: "initial-state property", name: p.to_string() }));
                    }
                    for (p, _) in self.checks.init.iter().filter(|(_, a)| *a > known) {
                        let why = format!(
                            "initial-state property {p} is unchecked on a state matched at line {}: its atom comes after {}, of a temporal property conform does not check, which raised an evaluation error first",
                            n.line.unwrap_or(0),
                            P::meta().live.atom_names.get(known as usize).copied().unwrap_or("an atom")
                        );
                        if !self.notes.contains(&why) {
                            self.notes.push(why);
                        }
                    }
                }
                (Via::Slot(_), Some(parent)) if !self.checks.action.is_empty() => {
                    step_bits.fill(0);
                    let failed = P::live_step(&self.nodes[parent].state, &self.nodes[id].state, true, &mut step_bits);
                    // the `[][A]_v` atoms are evaluated before any other, so an error in another
                    // (an unchecked temporal property's) leaves them all known
                    if failed != 0 && self.checks.action.iter().any(|(_, a)| *a == failed - 1) {
                        return Ok(Some(Failed { node: id, kind: "property evaluation error", name: atom_property(self.checks.action, failed - 1) }));
                    }
                    if let Some((p, _)) = self.checks.action.iter().find(|(_, a)| !holds(&step_bits, *a)) {
                        return Ok(Some(Failed { node: id, kind: "action property", name: p.to_string() }));
                    }
                }
                _ => {}
            }
            // a stuttering step repeats a state already checked
            if self.checks.invariants && !matches!(n.via, Via::Stutter) {
                let code = P::invariants_hold(&n.state);
                if code != 0 {
                    let (kind, name) = match InvFailure::parse::<P>(code)? {
                        InvFailure::Violated(n) => ("invariant", n),
                        InvFailure::EvalError(n) => ("invariant evaluation error", n),
                        InvFailure::Overflow(n) => ("invariant encoding overflow", n),
                    };
                    return Ok(Some(Failed { node: id, kind, name: name.to_string() }));
                }
            }
        }
        Ok(None)
    }

    /// The path to node `id` as trace steps, from its initial state
    fn trace(&self, id: usize) -> Result<Value> {
        let mut path = vec![id];
        while let Some(p) = self.nodes[*path.last().expect("never empty")].parent {
            path.push(p);
        }
        path.reverse();
        let mut steps = Vec::with_capacity(path.len());
        for (i, &n) in path.iter().enumerate() {
            let node = &self.nodes[n];
            let (action, call) = via_names::<P>(node.via);
            let mut step = state_json::<P>(&node.state)?;
            step["state"] = json!(i + 1);
            step["line"] = json!(node.line);
            step["action"] = json!(action);
            if let Some(c) = call {
                step["call"] = json!(c);
            }
            steps.push(step);
        }
        Ok(Value::Array(steps))
    }

    /// The candidates nearest to `o`: Init's states for the first observation, else the
    /// states the walk from `frontier` reaches, with the hidden states it took to them
    fn nearest(&mut self, frontier: Option<&[usize]>, o: &Observation) -> Result<Diagnosis<P::St>> {
        let mut near = Nearest::new(self.c.nearest);
        let mut offer = |t: &P::St, parent: Option<Ref>, via: Via| -> Result<()> {
            let diff = wrong::<P>(o, t, true)?;
            near.offer(Candidate { key: key::<P>(t), state: *t, parent, via, diff, action_ok: allowed(o, via) });
            Ok(())
        };
        let tmp = match frontier {
            None => {
                for s in P::init() {
                    offer(s, None, Via::Init)?;
                }
                Vec::new()
            }
            Some(f) => self.walk(f, o, &mut |t, r, via| offer(t, Some(r), via))?,
        };
        Ok(Diagnosis { best: near.best, tmp })
    }

    /// The report of observation `o`, which no state reached from `frontier` matches (Init's
    /// states when `frontier` is `None`)
    fn mismatch(&mut self, frontier: Option<&[usize]>, o: &Observation, log: &Log) -> Result<Value> {
        let Diagnosis { best, tmp } = self.nearest(frontier, o)?;
        let expected: serde_json::Map<String, Value> = o.vars.iter().map(|v| (P::meta().var_names[v.var].to_string(), v.raw.clone())).collect();
        let mut nearest = Vec::with_capacity(best.len());
        let mut from_node = None;
        for c in &best {
            // the steps from a matched state to the candidate, hidden ones first
            let mut steps = vec![c.via];
            let mut r = c.parent;
            while let Some(Ref::Tmp(i)) = r {
                steps.push(Via::Slot(tmp[i].slot));
                r = Some(tmp[i].parent);
            }
            steps.reverse();
            let from = match r {
                Some(Ref::Node(id)) => Some(id),
                _ => None,
            };
            from_node = from_node.or(from);
            let diff = c
                .diff
                .iter()
                .map(|&i| -> Result<Value> {
                    let v = &o.vars[i];
                    let actual = P::decode_var(&c.state, v.var)?;
                    let mut tla = String::new();
                    P::fmt_var(&c.state, v.var, &mut tla)?;
                    Ok(json!({"var": P::meta().var_names[v.var], "expected": v.raw, "actual": actual.to_json(), "actual_tla": tla}))
                })
                .collect::<Result<Vec<_>>>()?;
            let (action, call) = via_names::<P>(c.via);
            let mut entry = json!({
                "distance": c.distance(),
                "action": action,
                "action_matches": c.action_ok,
                "steps": steps.iter().map(|&v| via_names::<P>(v).0).collect::<Vec<_>>(),
                "state": state_json::<P>(&c.state)?,
                "diff": diff,
            });
            if let Some(c) = call {
                entry["call"] = json!(c);
            }
            if let Some(f) = from {
                entry["from_line"] = json!(self.nodes[f].line);
            }
            nearest.push(entry);
        }

        let mut out = json!({
            "line": o.line,
            "expected": {"vars": expected, "action": o.action.as_ref().map(|a| a.name.clone())},
            "nearest": nearest,
        });
        match frontier {
            None => out["init_states"] = json!(P::init().len()),
            Some(f) => {
                let shown = f.iter().take(self.c.nearest).map(|&id| state_json::<P>(&self.nodes[id].state)).collect::<Result<Vec<_>>>()?;
                let prev_line = log.steps.iter().rev().find(|s| s.line < o.line).map(|s| s.line);
                out["last_matched"] = json!({"line": prev_line, "total": f.len(), "states": shown});
                let trace_to = from_node.or_else(|| f.first().copied());
                if let Some(id) = trace_to {
                    out["trace"] = self.trace(id)?;
                }
                // a successor the model could not build never matches, and says why here
                let mut notes: Vec<String> = Vec::new();
                for &id in f {
                    let note = match P::overflow_action(&self.nodes[id].state) {
                        Some(OverflowAction::Slot(k)) => format!("from a state matched at line {}, action {} overflowed the state encoding or raised an evaluation error, so its successors are missing", prev_line.unwrap_or(0), trace::op_name(slot_name::<P>(k))),
                        Some(OverflowAction::Unnamed) => format!("from a state matched at line {}, an action overflowed the state encoding or raised an evaluation error, so its successors are missing", prev_line.unwrap_or(0)),
                        None => continue,
                    };
                    if !notes.contains(&note) {
                        notes.push(note);
                    }
                }
                if !notes.is_empty() {
                    out["notes"] = json!(notes);
                }
            }
        }
        Ok(out)
    }

    fn violation(&self, f: &Failed) -> Result<Value> {
        let node = &self.nodes[f.node];
        // a hidden state fails before the line whose match it leads to
        let line = node.line.or_else(|| self.nodes[f.node + 1..].iter().find_map(|n| n.line));
        Ok(json!({
            "line": line,
            "hidden": node.line.is_none(),
            "kind": f.kind,
            "name": f.name,
            "trace": self.trace(f.node)?,
        }))
    }
}

/// The property checked on the atom `atom`, or a label for it
fn atom_property(props: &[(&str, u32)], atom: u32) -> String {
    props.iter().find(|(_, a)| *a == atom).map_or_else(|| format!("property atom {atom}"), |(p, _)| p.to_string())
}

/// Checks the log `c.log` against the model `P`
pub fn run<P: Spec>(args: &GenArgs, c: &ConformArgs) -> Result<Value> {
    let start = Instant::now();
    let text = std::fs::read_to_string(&c.log).wrap_err_with(|| format!("read the log {}", c.log.display()))?;
    let meta = P::meta();
    // a log the spec's names do not resolve is the caller's to fix, which the report says
    // apart from the runner's own errors
    let log = match RawLog::parse(&text).and_then(|raw| raw.resolve(meta.var_names, meta.slot_names)) {
        Ok(log) => log,
        Err(e) => return Ok(json!({"status": "log_error", "log_error": {"line": e.line, "message": e.message}})),
    };
    let checks = Checks::of::<P>(args, c);
    let mut notes = Vec::new();
    if let Some(a) = &log.steps[0].action {
        notes.push(format!("line {} names action {}, but the first observation is matched against Init, so it is not checked", log.steps[0].line, a.name));
    }
    let unchecked: Vec<&str> = meta.live.checks.iter().map(|(p, _, _)| *p).collect();
    let checked_props: Vec<&str> = checks.init.iter().chain(checks.action).map(|(p, _)| *p).collect();
    let mut e = Engine::<P> { c, nodes: Vec::new(), checks, explored: 0, frontier_max: 0, notes: Vec::new() };

    let first = &log.steps[0];
    let mut initial = Vec::new();
    for s in P::init() {
        if wrong::<P>(first, s, false)?.is_empty() {
            e.nodes.push(Node { state: *s, parent: None, via: Via::Init, line: Some(first.line) });
            initial.push(e.nodes.len() - 1);
        }
    }
    if initial.len() > e.max() {
        bail!("more than --max-frontier {} initial states match log line {}; observe more variables, or raise --max-frontier", c.max_frontier, first.line);
    }

    let mut matched = 0usize;
    let mut outcome = json!({"verdict": "conforms"});
    let mut frontier: Vec<usize> = Vec::new();
    for (i, o) in log.steps.iter().enumerate() {
        let kept_from = e.nodes.len();
        let (next, keep_len) = if i == 0 { (std::mem::take(&mut initial), e.nodes.len()) } else { e.advance(&frontier, o)? };
        if next.is_empty() {
            let (verdict, prev) = if i == 0 { ("init_mismatch", None) } else { ("transition_mismatch", Some(frontier.as_slice())) };
            outcome = json!({"verdict": verdict, "mismatch": e.mismatch(prev, o, &log)?});
            break;
        }
        frontier = next;
        matched += 1;
        e.frontier_max = e.frontier_max.max(frontier.len());
        // the first observation's nodes were kept before the loop
        if let Some(f) = e.check_from(if i == 0 { 0 } else { kept_from })? {
            outcome = json!({"verdict": "violation", "violation": e.violation(&f)?});
            break;
        }
        // the other steps into the matches are checked, and no later line steps from them
        e.nodes.truncate(keep_len);
    }
    notes.append(&mut e.notes);

    let conforms = outcome["verdict"] == "conforms";
    let mut report = json!({
        "observations": log.steps.len(),
        "matched": matched,
        "hidden": c.hidden,
        "stutter": !c.no_stutter,
        "explored": e.explored,
        "frontier_max": e.frontier_max,
        "frontier": if conforms { frontier.len() } else { 0 },
        "seconds": start.elapsed().as_secs_f64(),
        "checked": {"invariants": if e.checks.invariants { meta.invariant_names.to_vec() } else { Vec::new() }, "properties": checked_props},
        "unchecked_properties": unchecked,
        "notes": notes,
    });
    if let (Some(r), Value::Object(o)) = (report.as_object_mut(), outcome) {
        r.extend(o);
    }
    Ok(json!({"status": if conforms { "ok" } else { "nonconforming" }, "conform": report}))
}

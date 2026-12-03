//! The shortest counterexample search, independent of the backend that computes successors
//!
//! A search that stopped on a failed invariant or a deadlock records no parents, so the
//! trace explores the model again breadth first, only to the depth where it stopped, keeping
//! each level's states with their parent and the slot that built them. The backend expands
//! states in level order and reports each state's successors in the order Next emits them;
//! the first occurrence of each fingerprint is kept, in that order, so the trace is the one
//! the CPU runner's `host/src/trace.rs` finds, and the one TLC's single-worker search prints
//! wherever the shortest path is unique

use std::collections::HashSet;
use std::fmt;
use std::hash::{BuildHasherDefault, Hasher};

/// The most states a trace search keeps unless told otherwise, the runner's `--trace-limit`
pub const DEFAULT_LIMIT: u64 = 1 << 26;

/// What stopped the run, which the trace leads to
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// A state whose invariant code (0 when every invariant holds) is this nonzero code
    Invariant(u32),
    /// A state Next generates no successor from
    Deadlock,
}

/// States with the facts a search needs about each, as an `Expand` returns them
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct States {
    /// `words` words per state, back to back
    pub words: Vec<u64>,
    pub fingerprints: Vec<u64>,
    /// Each state's invariant code: 0, or the code of the first invariant that fails
    pub codes: Vec<u32>,
}

impl States {
    pub fn len(&self) -> usize {
        self.fingerprints.len()
    }

    pub fn is_empty(&self) -> bool {
        self.fingerprints.is_empty()
    }
}

/// The successors of the first `done` states of a run
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Expansion {
    /// How many states of the run, from its first, this expanded: at least one, and fewer
    /// than all only when their successors would not fit in the backend's memory at once
    pub done: usize,
    /// The first expanded state, by index into the run, from which Next generates nothing
    pub dead: Option<usize>,
    /// Every successor the CONSTRAINT keeps, grouped by parent in the run's order and in the
    /// order Next emits them within a parent
    pub kids: States,
    /// Each kid's parent, by index into the run
    pub parents: Vec<u32>,
    /// The slot that built each kid
    pub slots: Vec<u32>,
}

/// A backend's successor function, run over many states at once
pub trait Expand {
    type Error: fmt::Display;

    /// Words per state
    fn words(&self) -> usize;

    /// Init's states that satisfy the CONSTRAINT, in Init's order
    fn init(&mut self) -> Result<States, Self::Error>;

    /// The successors of `states` (`words` words each, at least one and at most `max_run`
    /// states), or of as many of its first states as fit at once
    fn expand(&mut self, states: &[u64]) -> Result<Expansion, Self::Error>;

    /// The most states `expand` takes at once
    fn max_run(&self) -> usize;
}

/// A shortest path from an initial state to a state that fails as `target` says
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Path {
    pub target: Target,
    /// The states, `words` words each, from an initial state to the failing one
    pub states: Vec<Vec<u64>>,
    /// The slot that takes `states[i]` to `states[i + 1]`
    pub slots: Vec<u32>,
}

/// Why no trace was found
#[derive(Debug)]
pub enum Error<E> {
    /// The search needed more states than `--trace-limit`
    Limit(u64),
    /// Every reachable state was explored without reaching the reported failure
    Unreached(u64),
    /// The backend failed
    Expand(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Limit(limit) => {
                write!(f, "the trace search passed --trace-limit ({limit} states)")
            }
            Error::Unreached(total) => write!(
                f,
                "the trace search explored {total} states without reaching the failure the run reported"
            ),
            Error::Expand(e) => write!(f, "{e}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

/// The fingerprints are hashes already, so the set uses them as they are
#[derive(Default)]
struct FpHasher(u64);

impl Hasher for FpHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        // only u64 fingerprints are hashed; fold anything else in rather than panic
        for b in bytes {
            self.0 = self.0.rotate_left(8) ^ u64::from(*b);
        }
    }

    fn write_u64(&mut self, x: u64) {
        self.0 = x;
    }
}

type FpSet = HashSet<u64, BuildHasherDefault<FpHasher>>;

/// One level of the search: its states, and for each the index of its parent in the level
/// before and the slot that built it
#[derive(Default)]
struct Level {
    words: Vec<u64>,
    parents: Vec<usize>,
    slots: Vec<u32>,
}

impl Level {
    fn len(&self, w: usize) -> usize {
        self.words.len() / w.max(1)
    }
}

/// Finds a shortest path to a state that fails as `target` says, keeping at most `limit`
/// states and buffering at most `limit` successors of a level, under the CPU runner's rules
/// so both find a trace, or pass the limit, on the same models. A state failing with the
/// reported invariant code ends the path even when another invariant fails at the same
/// depth: the run may have stopped on it before it saw the rest of its level
pub fn reconstruct<X: Expand>(
    x: &mut X,
    target: Target,
    limit: u64,
) -> Result<Path, Error<X::Error>> {
    let w = x.words().max(1);
    let hit = |code: u32| matches!(target, Target::Invariant(want) if code == want);
    let mut seen = FpSet::default();
    let mut levels: Vec<Level> = Vec::new();

    let init = x.init().map_err(Error::Expand)?;
    let mut first = Level::default();
    let mut bad = None;
    for i in 0..init.len() {
        if seen.insert(init.fingerprints[i]) {
            if bad.is_none() && hit(init.codes[i]) {
                bad = Some(first.len(w));
            }
            first
                .words
                .extend_from_slice(&init.words[i * w..(i + 1) * w]);
            first.parents.push(usize::MAX);
            first.slots.push(u32::MAX);
        }
    }
    let mut total = first.len(w) as u64;
    if total > limit {
        return Err(Error::Limit(limit));
    }
    levels.push(first);

    // (level, index) of the state the trace ends in
    let end = loop {
        let d = levels.len() - 1;
        if let Some(i) = bad {
            break (d, i);
        }
        let n = levels[d].len(w);
        if n == 0 {
            return Err(Error::Unreached(total));
        }

        // as the runner does, the level's successors not seen before it count against the
        // limit before they are deduplicated, and past it a deadlock search only looks on
        // for a state with no successor
        let mut next = Level::default();
        let mut fresh = FpSet::default();
        let mut held = 0u64;
        let mut dead = None;
        let run = x.max_run().max(1);
        let mut start = 0;
        while start < n {
            let len = run.min(n - start);
            let out = x
                .expand(&levels[d].words[start * w..(start + len) * w])
                .map_err(Error::Expand)?;
            assert!(
                (1..=len).contains(&out.done),
                "a backend expanded {} of {len} states",
                out.done
            );
            // the run reports a deadlock only when the level's successors hold every
            // invariant, so a deadlocked state in this level ends the path
            if let (Target::Deadlock, Some(i)) = (target, out.dead) {
                dead = Some(start + i);
                break;
            }
            let kids = &out.kids;
            for k in 0..kids.len() {
                if held > limit {
                    break;
                }
                let fp = kids.fingerprints[k];
                if seen.contains(&fp) {
                    continue;
                }
                held += 1;
                if !fresh.insert(fp) {
                    continue;
                }
                if bad.is_none() && hit(kids.codes[k]) {
                    bad = Some(next.len(w));
                }
                next.words
                    .extend_from_slice(&kids.words[k * w..(k + 1) * w]);
                next.parents.push(start + out.parents[k] as usize);
                next.slots.push(out.slots[k]);
            }
            if held > limit && target != Target::Deadlock {
                return Err(Error::Limit(limit));
            }
            start += out.done;
        }
        if let Some(i) = dead {
            break (d, i);
        }
        if held > limit {
            return Err(Error::Limit(limit));
        }
        seen.extend(fresh);
        total += next.len(w) as u64;
        if total > limit {
            return Err(Error::Limit(limit));
        }
        levels.push(next);
    };

    let (mut d, mut i) = end;
    let state = |lv: &Level, i: usize| lv.words[i * w..(i + 1) * w].to_vec();
    let mut states = vec![state(&levels[d], i)];
    let mut slots = Vec::new();
    while d > 0 {
        slots.push(levels[d].slots[i]);
        i = levels[d].parents[i];
        d -= 1;
        states.push(state(&levels[d], i));
    }
    states.reverse();
    slots.reverse();
    Ok(Path {
        target,
        states,
        slots,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// x counts up from its initial values by 1 (slot 0) or 2 (slot 1) to `top`, which
    /// deadlocks; the invariant `x # bad` fails with code 1. The fingerprint is x itself
    struct Counter {
        init: Vec<u64>,
        top: u64,
        bad: u64,
        run: usize,
        calls: usize,
        /// How many times each successor is emitted, as a slot TLC counts more than once
        copies: usize,
    }

    impl Expand for Counter {
        type Error = String;

        fn words(&self) -> usize {
            1
        }

        fn init(&mut self) -> Result<States, String> {
            Ok(States {
                words: self.init.clone(),
                fingerprints: self.init.clone(),
                codes: self
                    .init
                    .iter()
                    .map(|&x| u32::from(x == self.bad))
                    .collect(),
            })
        }

        fn expand(&mut self, states: &[u64]) -> Result<Expansion, String> {
            self.calls += 1;
            assert!(states.len() <= self.run);
            // a backend may stop short of the run; this one takes at most 3 states a call
            let states = &states[..states.len().min(3)];
            let mut e = Expansion {
                done: states.len(),
                ..Expansion::default()
            };
            for (i, &x) in states.iter().enumerate() {
                if x >= self.top {
                    e.dead.get_or_insert(i);
                    continue;
                }
                for (slot, step) in [(0, 1), (1, 2)].repeat(self.copies) {
                    let t = (x + step).min(self.top);
                    e.kids.words.push(t);
                    e.kids.fingerprints.push(t);
                    e.kids.codes.push(u32::from(t == self.bad));
                    e.parents.push(i as u32);
                    e.slots.push(slot);
                }
            }
            Ok(e)
        }

        fn max_run(&self) -> usize {
            self.run
        }
    }

    fn counter(init: &[u64], top: u64, bad: u64, run: usize) -> Counter {
        Counter {
            init: init.to_vec(),
            top,
            bad,
            run,
            calls: 0,
            copies: 1,
        }
    }

    #[test]
    fn finds_the_first_shortest_path_in_level_order() {
        // level 2 is [3, 4], 3 first as 1's new successor, so 5 is 3 + 2 rather than 4 + 1
        let mut c = counter(&[0], 9, 5, 1);
        let p = reconstruct(&mut c, Target::Invariant(1), 100).unwrap();
        assert_eq!(p.states, vec![vec![0], vec![1], vec![3], vec![5]]);
        assert_eq!(p.slots, vec![0, 1, 1]);
        // the result does not depend on how many states a run expands at once
        for run in [2, 3, 64] {
            let q = reconstruct(&mut counter(&[0], 9, 5, run), Target::Invariant(1), 100).unwrap();
            assert_eq!(q, p, "run {run}");
        }
    }

    #[test]
    fn initial_failures_and_deadlocks() {
        let p = reconstruct(&mut counter(&[3, 7, 7], 9, 7, 4), Target::Invariant(1), 10).unwrap();
        assert_eq!(p.states, vec![vec![7]]);
        assert!(p.slots.is_empty());

        // level 4 is [8, 9], and 9 deadlocks: 1 -> 3 -> 5 -> 7 -> 9
        let d = reconstruct(&mut counter(&[1], 9, 100, 1), Target::Deadlock, 100).unwrap();
        assert_eq!(d.states.last(), Some(&vec![9]));
        assert_eq!(d.states.len(), 5);
    }

    #[test]
    fn applies_the_limit_as_the_cpu_runner_does() {
        // a deadlock later in a level is still found once the level's successors pass the
        // limit: 1, 2, 5 and 6 are four successors over a limit of 3, and 9 deadlocks
        let d = reconstruct(&mut counter(&[0, 4, 9], 9, 100, 1), Target::Deadlock, 3).unwrap();
        assert_eq!(d.states, vec![vec![9]]);
        let e = reconstruct(&mut counter(&[0, 4, 9], 9, 6, 1), Target::Invariant(1), 3);
        assert!(matches!(e, Err(Error::Limit(3))), "{e:?}");
        // successors added after the level's states count only once the level is done
        let d = reconstruct(&mut counter(&[0, 9], 9, 100, 1), Target::Deadlock, 2).unwrap();
        assert_eq!(d.states, vec![vec![9]]);
        // a failure in a level whose states pass the limit is not reached, even when it is
        // the level's first new state: 0 -> [1, 2] holds three states
        let e = reconstruct(&mut counter(&[0], 9, 1, 1), Target::Invariant(1), 2).unwrap_err();
        assert!(matches!(e, Error::Limit(2)), "{e}");
        let p = reconstruct(&mut counter(&[0], 9, 1, 1), Target::Invariant(1), 3).unwrap();
        assert_eq!(p.states, vec![vec![0], vec![1]]);
        // every copy of a successor counts before they are deduplicated: 0 -> [1, 2, 1, 2]
        let twice = || Counter {
            copies: 2,
            ..counter(&[0], 9, 1, 1)
        };
        let e = reconstruct(&mut twice(), Target::Invariant(1), 3).unwrap_err();
        assert!(matches!(e, Error::Limit(3)), "{e}");
        let p = reconstruct(&mut twice(), Target::Invariant(1), 4).unwrap();
        assert_eq!(p.states, vec![vec![0], vec![1]]);
        assert_eq!(p.slots, vec![0]);
    }

    #[test]
    fn stops_at_the_limit_and_when_nothing_fails() {
        let e = reconstruct(&mut counter(&[0], 50, 40, 8), Target::Invariant(1), 10).unwrap_err();
        assert_eq!(
            e.to_string(),
            "the trace search passed --trace-limit (10 states)"
        );
        let e = reconstruct(&mut counter(&[0], 5, 100, 8), Target::Invariant(1), 100).unwrap_err();
        assert!(matches!(e, Error::Unreached(6)), "{e}");
    }
}

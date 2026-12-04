//! Live progress of a long search, for `warpspec check` and `warpspec tlc` to show while the
//! runner works
//!
//! With `WARPSPEC_PROGRESS` set, the drivers publish what they have counted at each level
//! boundary (and a simulation after each block of behaviors), and a background thread writes
//! the latest counts to stderr, at most every [`TICK`], as one line starting with [`PREFIX`]
//! and holding a JSON object. `warpspec` reads those lines off the runner's stderr and keeps
//! them out of the rest of it. The search itself only stores a few numbers under a lock once a
//! level, so a run without the variable, or with it, pays nothing measurable

use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};

/// The variable that turns progress lines on
pub const ENV: &str = "WARPSPEC_PROGRESS";
/// What starts a progress line on stderr; the rest of the line is a JSON object
pub const PREFIX: &str = "warpspec-progress ";
/// How often the background thread writes the latest counts, when they changed
const TICK: Duration = Duration::from_millis(250);

/// What a search has counted so far
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Snapshot {
    /// A breadth-first search at the start of expanding level `depth`, with `init` distinct
    /// initial states once it has seen level 1 start
    Bfs { depth: u64, generated: u64, distinct: u64, queue: u64, init: Option<u64> },
    /// A depth-first search with `init` distinct initial states, iterating to behaviors of
    /// `depth` states
    Dfid { depth: u64, generated: u64, distinct: u64, init: u64 },
    /// A simulation, after `traces` behaviors
    Simulate { generated: u64, traces: u64 },
}

impl Snapshot {
    fn to_json(self) -> Value {
        match self {
            Snapshot::Bfs { depth, generated, distinct, queue, init } => {
                json!({"kind": "bfs", "depth": depth, "generated": generated, "distinct": distinct, "queue": queue, "init": init})
            }
            Snapshot::Dfid { depth, generated, distinct, init } => {
                json!({"kind": "dfid", "depth": depth, "generated": generated, "distinct": distinct, "init": init})
            }
            Snapshot::Simulate { generated, traces } => json!({"kind": "simulate", "generated": generated, "traces": traces}),
        }
    }
}

/// The latest counts, and whether the thread has written them
struct Latest {
    snapshot: Option<Snapshot>,
    dirty: bool,
    /// Distinct initial states, once level 1 started
    init: Option<u64>,
}

static LATEST: Mutex<Latest> = Mutex::new(Latest { snapshot: None, dirty: false, init: None });

/// Whether this process writes progress lines; the first call starts the writer thread
fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os(ENV).is_some_and(|v| !v.is_empty() && v != "0");
        if on {
            let started = std::thread::Builder::new().name("progress".into()).spawn(|| {
                loop {
                    std::thread::sleep(TICK);
                    write_latest();
                }
            });
            return started.is_ok();
        }
        on
    })
}

fn write_latest() {
    let snapshot = {
        let mut l = LATEST.lock().unwrap_or_else(PoisonError::into_inner);
        if !l.dirty {
            return;
        }
        l.dirty = false;
        l.snapshot
    };
    if let Some(s) = snapshot {
        eprintln!("{PREFIX}{}", s.to_json());
    }
}

/// Records `snapshot` as the search's latest counts
pub fn publish(snapshot: Snapshot) {
    if !enabled() {
        return;
    }
    let mut l = LATEST.lock().unwrap_or_else(PoisonError::into_inner);
    l.snapshot = Some(snapshot);
    l.dirty = true;
}

/// Records a breadth-first search starting level `depth` with `queue` states to expand
///
/// The counts are kept with or without progress lines, since a search that stops on a
/// violation reports them as where it stopped (see [`last_level`])
pub fn level(depth: u64, generated: u64, distinct: u64, queue: u64) {
    let on = enabled();
    let mut l = LATEST.lock().unwrap_or_else(PoisonError::into_inner);
    // as level 1 starts, every distinct state is an initial one
    if depth == 1 {
        l.init = Some(distinct);
    }
    l.snapshot = Some(Snapshot::Bfs { depth, generated, distinct, queue, init: l.init });
    l.dirty = on;
}

/// The counts of the last level a breadth-first search started, as JSON: what TLC reports as
/// its totals when the search stops on a violation or an error
pub fn last_level() -> Option<Value> {
    match LATEST.lock().unwrap_or_else(PoisonError::into_inner).snapshot {
        Some(Snapshot::Bfs { depth, generated, distinct, queue, init }) => {
            Some(json!({"depth": depth, "generated": generated, "distinct": distinct, "queue": queue, "init": init}))
        }
        _ => None,
    }
}

/// Adds a block of simulated behaviors to the simulation's counts
pub fn simulated(generated: u64, traces: u64) {
    if !enabled() {
        return;
    }
    let mut l = LATEST.lock().unwrap_or_else(PoisonError::into_inner);
    let (g, t) = match l.snapshot {
        Some(Snapshot::Simulate { generated, traces }) => (generated, traces),
        _ => (0, 0),
    };
    l.snapshot = Some(Snapshot::Simulate { generated: g + generated, traces: t + traces });
    l.dirty = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_carry_each_kind_of_count() {
        let bfs = Snapshot::Bfs { depth: 3, generated: 10, distinct: 7, queue: 2, init: Some(1) }.to_json();
        assert_eq!(bfs, json!({"kind": "bfs", "depth": 3, "generated": 10, "distinct": 7, "queue": 2, "init": 1}));
        let sim = Snapshot::Simulate { generated: 5, traces: 1 }.to_json();
        assert_eq!(sim, json!({"kind": "simulate", "generated": 5, "traces": 1}));
        let dfid = Snapshot::Dfid { depth: 4, generated: 9, distinct: 6, init: 2 }.to_json();
        assert_eq!(dfid, json!({"kind": "dfid", "depth": 4, "generated": 9, "distinct": 6, "init": 2}));
    }
}

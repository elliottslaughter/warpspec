//! proto measurement, not for upstream: a hook the plain CPU search calls at each level
//! boundary (the runner sets it under `WARPSPEC_ARENA_MEM`), and `WARPSPEC_STOP_DEPTH`, which
//! ends the search after that depth's progress line

use std::sync::OnceLock;

/// A level boundary: the next level's states, about to be expanded, and the search's memory
pub struct Level {
    pub depth: u64,
    pub distinct: u64,
    pub generated: u64,
    pub width: u64,
    pub table_bytes: u64,
    pub hot_bytes: u64,
    pub frontier_bytes: u64,
}

pub static HOOK: OnceLock<fn(&Level)> = OnceLock::new();

/// The depth after whose progress line the search stops, from `WARPSPEC_STOP_DEPTH`
pub fn stop_depth() -> u64 {
    static D: OnceLock<u64> = OnceLock::new();
    *D.get_or_init(|| std::env::var("WARPSPEC_STOP_DEPTH").ok().and_then(|v| v.parse().ok()).unwrap_or(u64::MAX))
}

/// VmRSS in bytes
pub fn rss() -> u64 {
    std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|s| s.split_whitespace().nth(1).and_then(|x| x.parse::<u64>().ok()))
        .map_or(0, |p| p * 4096)
}

/// Called at each level boundary, after the progress line
pub fn level(l: &Level) {
    if let Some(h) = HOOK.get() {
        h(l);
    }
    if l.depth >= stop_depth() {
        eprintln!("meas: stop at depth {} distinct {} generated {} rss {}", l.depth, l.distinct, l.generated, rss());
        std::process::exit(0);
    }
}

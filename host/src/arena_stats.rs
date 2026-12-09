//! proto-arena-stats, not for upstream: a hook the plain CPU search calls at each level
//! boundary, which the Cranelift runner sets only under `WARPSPEC_ARENA_STATS`, to measure
//! what a model's interned arena holds (`warpspec_intern::stats`)

use std::sync::OnceLock;

/// A level boundary: the next level's states, about to be expanded, and the search's memory
pub struct LevelCtx<'a> {
    /// The depth of the states in the level, as the progress lines count it
    pub depth: u64,
    pub distinct: u64,
    pub generated: u64,
    pub width: u64,
    pub table_bytes: u64,
    /// The compact set's bytes, once the table's keys moved there
    pub hot_bytes: u64,
    pub frontier_bytes: u64,
    pub threads: usize,
    /// Calls `f(block, state)` for each of the level's states
    pub each_state: &'a dyn Fn(&mut dyn FnMut(usize, &[u64])),
}

/// The hook; unset, the search calls nothing
pub static HOOK: OnceLock<fn(&LevelCtx<'_>)> = OnceLock::new();

/// The bytes `data` packs to with zstd at `level`
pub fn zstd_size(data: &[u8], level: i32) -> usize {
    zstd::bulk::compress(data, level).map_or(usize::MAX, |v| v.len())
}

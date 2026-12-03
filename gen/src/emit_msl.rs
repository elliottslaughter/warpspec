//! Lowering a generated model to MSL for the Metal backend (metal/)
//!
//! warpspec-lir does the work: it reads the generator's Rust text into its typed IR and
//! emits that as MSL, in the shape metal/msl/bfs.metal expects: `successors`,
//! `invariants_hold`, `fingerprint` and `CHECK_DEADLOCK` over `State = array<ulong, WS_W>`.
//! This module adds the JSON object of facts the host needs (Init's states, the invariants'
//! names, words per state), which `warpspec_metal::ModelMeta` reads
//!
//! This file depends only on warpspec-lir and serde_json, so metal/'s tests include it by
//! path to lower the checked-in models without the TLA+ front end

use warpspec_lir::{Blocker, Dialect};

/// A model lowered to MSL, and the facts about it the host reads
pub struct Lowered {
    pub msl: String,
    pub meta: serde_json::Value,
}

/// Lowers the generated model `src` (the generator's Rust output), named `name` in reports, or
/// gives what keeps it off Metal
pub fn lower(src: &str, name: &str) -> Result<Lowered, Blocker> {
    let module = warpspec_lir::lower(src)?;
    let msl = warpspec_lir::emit(&module, Dialect::Msl)?;
    let m = &module.meta;
    let meta = serde_json::json!({
        "name": name,
        "words": m.words,
        "init": m.init,
        "init_generated": m.init_generated,
        "check_deadlock": m.check_deadlock,
        "invariant_names": m.invariant_names,
        "inv_eval_error": m.inv_eval_error,
        "inv_overflow": m.inv_overflow,
        "live": m.live,
        "symmetry": m.symmetry,
    });
    Ok(Lowered { msl, meta })
}

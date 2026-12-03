//! Lowering a generated model to MSL for the Metal backend (metal/)
//!
//! warpspec-lir does the work: it reads the generator's Rust text into its typed IR and
//! emits that as MSL, in the shape metal/msl/bfs.metal expects: `successors`,
//! `invariants_hold`, `fingerprint` and `CHECK_DEADLOCK` over `State = array<ulong, WS_W>`.
//! This module adds the JSON object of facts the host needs (Init's states, the invariants'
//! names, words per state), which `warpspec_metal::ModelMeta` reads, and the
//! `traced_successors` function metal/msl/trace.metal's counterexample kernels call
//!
//! This file depends only on warpspec-lir and serde_json, so metal/'s tests include it by
//! path to lower the checked-in models without the TLA+ front end

use warpspec_lir::gpu::Kind;
use warpspec_lir::ir::{ConstVal, Module};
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
    let msl = warpspec_lir::emit(&module, Dialect::Msl)? + &traced_successors(&module)?;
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

/// `traced_successors` around the build of one slot `k`, which `TRACED` or `TRACED_FAMILY`
/// supply
const TRACED_HEAD: &str = "
template <typename F> inline uint traced_successors(thread const State& s, thread F& f) {
    auto m = m_enabled(s);
    uint n = 0u;
    for (ulong w = 0ul; w < m_MASK_WORDS; w++) {
        ulong b = m[w];
        while (b != 0ul) {
            uint k = uint(w) * 64u + ws_trailing_zeros(b);
            b &= b - 1ul;
";
const TRACED_TAIL: &str = "        }
    }
    return n;
}
";
/// One build of slot `k`, emitted once per copy TLC counts, as `successors` emits them
const TRACED: &str = "            State t = s;
            uint r = m_build(s, t, k);
            if ((r & 3u) != m_DISABLED) {
                n += r >> 2;
            }
            if ((r & 3u) == m_BUILT) {
                for (uint j = r >> 2; j > 0u; j--) {
                    f.emit(k, t);
                }
            }
";
/// A family slot builds one successor per value its cursor walks, until the cursor is done
const TRACED_FAMILY: &str = "            array<ulong, @FAM@> it = ws_fill<ulong, @FAM@>(0ul);
            while (true) {
                State t = s;
                uint r = m_build(s, t, k, it);
                if ((r & 3u) != m_DISABLED) {
                    n += r >> 2;
                }
                if ((r & 3u) == m_BUILT) {
                    for (uint j = r >> 2; j > 0u; j--) {
                        f.emit(k, t);
                    }
                }
                if (m_cursor_done(it)) {
                    break;
                }
            }
";

/// The model's successors with the slot that built each, in the order `successors` emits
/// them: `f.emit(k, t)` for each successor `t` slot `k` builds, returning what `successors`
/// returns (0 is a deadlock). The kernels hold no copy of the Rust `trace` module, so this is
/// written over the slot functions every generated model has, `enabled` and `build`
fn traced_successors(m: &Module) -> Result<String, Blocker> {
    for name in ["enabled", "build"] {
        if m.func(name).is_none() {
            return Err(unsupported(format!("the model has no {name}")));
        }
    }
    let body = if m.func("cursor_done").is_some() {
        let fam = m
            .consts
            .iter()
            .find_map(|c| match (c.name.as_str(), &c.value) {
                ("FAM", ConstVal::Int(v)) => Some(*v),
                _ => None,
            })
            .ok_or_else(|| unsupported("the model has cursor_done but no FAM".into()))?;
        TRACED_FAMILY.replace("@FAM@", &fam.to_string())
    } else {
        TRACED.to_string()
    };
    Ok(TRACED_HEAD.to_string() + &body + TRACED_TAIL)
}

/// A generated model without the slot functions the trace kernels call, which no generator
/// writes, so it is warpspec's bug rather than the spec's
fn unsupported(why: String) -> Blocker {
    Blocker::new(
        Kind::UnsupportedConstruct,
        format!("the counterexample kernels cannot be lowered: {why}"),
        "none in the spec: report it with the spec",
    )
}

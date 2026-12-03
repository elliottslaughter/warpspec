//! warpspec-ptx: the CUDA backend's kernels written straight to PTX, with no compiler
//!
//! The CUDA backend normally compiles the model's CUDA C++ with NVRTC. On a machine with the
//! NVIDIA driver but no NVRTC, this crate writes the same kernels as PTX text from the model's
//! [`warpspec_lir::ir::Module`], which the driver's own JIT compiles when it loads the module.
//! The kernels keep cu/bfs.cuh's names, parameters, counters and table layouts, so the host
//! search runs them unchanged ([`kernels`] has the details)
//!
//! The PTX is generated as an instruction list ([`isa`]) and printed, every model function
//! inlined into its caller ([`lower`]). Integers keep Rust's release semantics, and what a
//! release build panics on traps. What the translation does not cover, and integers wider
//! than 64 bits, fail with a [`Blocker`] before anything runs

mod isa;
mod kernels;
mod lower;

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

use std::fmt;

use warpspec_lir::gpu::{Blocker, Kind};
use warpspec_lir::ir::Module;

/// The widest integer the PTX lowering holds
pub const MAX_INT_BITS: u32 = 64;

/// The backend's name in blockers and notes
pub const BACKEND: &str = "direct PTX";

/// The GPU architecture the PTX targets, such as `sm_89`
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Target {
    sm: u32,
    version: (u32, u32),
}

/// The architectures with PTX's first ISA version for each; a newer GPU runs PTX for the
/// highest of them below it
const TARGETS: &[(u32, (u32, u32))] = &[
    (70, (6, 0)),
    (72, (6, 1)),
    (75, (6, 3)),
    (80, (7, 0)),
    (86, (7, 1)),
    (87, (7, 4)),
    (89, (7, 8)),
    (90, (7, 8)),
    (100, (8, 6)),
    (103, (8, 8)),
    (110, (9, 0)),
    (120, (8, 7)),
    (121, (8, 8)),
];

/// The oldest architecture the kernels support: they use `shfl.sync`, relaxed loads and
/// `brx.idx`
pub const MIN_SM: u32 = 70;

impl Target {
    /// The target for compute capability `sm` (89 for `sm_89`): the highest known
    /// architecture not newer than it, as the driver runs PTX for an older architecture on a
    /// newer GPU; `None` below [`MIN_SM`]
    pub fn new(sm: u32) -> Option<Self> {
        TARGETS
            .iter()
            .rev()
            .find(|(s, _)| *s <= sm)
            .map(|&(sm, version)| Target { sm, version })
    }

    /// The target an arch name such as `sm_89`, `sm_90a` or `compute_120` names
    pub fn parse(arch: &str) -> Option<Self> {
        let rest = arch
            .strip_prefix("sm_")
            .or_else(|| arch.strip_prefix("compute_"))?;
        let digits = rest.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        Self::new(digits.parse().ok()?)
    }

    /// The compute capability, 89 for `sm_89`
    pub fn sm(self) -> u32 {
        self.sm
    }

    /// The `.version` of the PTX, as (major, minor)
    pub fn ptx_version(self) -> (u32, u32) {
        self.version
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "sm_{}", self.sm)
    }
}

/// The PTX module of the model `m` for `target`: the kernels `ws_seed`, `ws_expand`,
/// `ws_fingerprints`, `ws_filter` and `ws_vinsert`, or the blocker that keeps the model off
/// this backend. The module goes through [`warpspec_lir::opt::optimize`] first, as for
/// Cranelift, since the driver's JIT does less of that folding than NVVM. Liveness is not
/// checked here, so `m.live` is ignored. A model that checks the states CONSTRAINT or
/// ACTION_CONSTRAINT prunes (`Meta::pruned_checks`) is refused: its lowering dropped those
/// checks, so a search on the kernels would pass a violation only a pruned state shows
pub fn emit(m: &Module, target: Target) -> Result<String, Blocker> {
    if m.meta.pruned_checks {
        return Err(Blocker::pruned_checks(BACKEND));
    }
    emit_skipping_pruned_checks(m, target)
}

/// [`emit`] for a model that may check pruned states, leaving those checks out: for a caller
/// that only assembles or counts what the kernels keep, and never reports a verdict on them
pub fn emit_skipping_pruned_checks(m: &Module, target: Target) -> Result<String, Blocker> {
    let widest = m.widest_int();
    if widest > MAX_INT_BITS {
        return Err(Blocker::new(
            Kind::WideInteger {
                bits: widest,
                limit: MAX_INT_BITS,
            },
            format!(
                "the model holds {widest}-bit integers, and the {BACKEND} backend's integers \
                 hold at most {MAX_INT_BITS} bits"
            ),
            format!("narrow the state so every value packs into {MAX_INT_BITS} bits"),
        ));
    }
    let ptx = kernels::module(&warpspec_lir::opt::optimize(m), target, m.meta.symmetry)
        .map_err(|why| Blocker::construct(BACKEND, why))?;
    Ok(ptx.print())
}

/// [`emit`] for the generator's Rust model `src`, lowered first
pub fn emit_model(src: &str, target: Target) -> Result<String, Blocker> {
    emit(&warpspec_lir::lower(src)?, target)
}

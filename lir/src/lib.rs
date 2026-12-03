//! warpspec-lir: the typed, structured IR between the generator's Rust model and every
//! backend that does not compile Rust
//!
//! The generator writes its model as Rust (gen/src/emit.rs), which the CPU backend and the
//! cuda-oxide kernels compile as is. Backends in other languages read it through this crate:
//! [`rust::lower`] parses the model's device subset into a [`ir::Module`], in which every
//! expression is typed and every integer operation has Rust's release semantics, and
//! [`c::emit`] writes that module in a C-family [`c::Dialect`] (MSL for Metal, CUDA C++ for
//! NVRTC, portable C99 for a host C compiler). A backend that needs a new language adds a dialect or an emitter over the IR, not
//! another reading of the Rust. [`interp`] evaluates the IR directly with the same semantics,
//! an oracle to test a backend against
//!
//! Both steps fail with a [`gpu::Blocker`], the structured reason a model cannot run on that
//! GPU backend, which the generator and the CLI extend and report

pub mod analysis;
pub mod c;
mod c99;
pub mod cabi;
pub mod gpu;
pub mod interp;
pub mod ir;
pub mod meta;
mod msl_trace;
pub mod opt;
pub mod rust;

pub use c::{Dialect, emit};
pub use cabi::lower_library;
pub use gpu::Blocker;
pub use meta::ModelMeta;
pub use rust::lower;

/// A model lowered to a dialect, with the facts its host needs
#[derive(Clone, Debug)]
pub struct Lowered {
    pub code: String,
    pub meta: ModelMeta,
    /// Why the backend cannot run the liveness pass the cfg's PROPERTIES need, if it cannot
    pub live_off: Option<LiveOff>,
}

/// Why a backend cannot run a model's liveness pass
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LiveOff {
    /// The backend has no liveness pass (CUDA, whose checks hand liveness to the CPU)
    Backend,
    /// The atoms are outside what the lowering translates, for the reason given
    Atoms(String),
    /// The cfg has a SYMMETRY, by which Metal's pass does not reduce its graph (the CPU's
    /// does, for the initial and `[][A]_v` conjuncts the generator allows with one)
    Symmetry,
}

impl LiveOff {
    /// The reason, as the metadata gives it, for the backend `dialect` targets
    pub fn why(&self, dialect: Dialect) -> String {
        match self {
            LiveOff::Backend => format!("the {} backend has no liveness pass", dialect.backend()),
            LiveOff::Atoms(why) => why.clone(),
            LiveOff::Symmetry => {
                "the Metal liveness pass does not reduce its graph by the cfg's SYMMETRY".into()
            }
        }
    }
}

/// Whether `dialect`'s backend runs the liveness pass: Metal's GPU pass, and the CPU host
/// drivers that run a C model library. CUDA hands liveness to the CPU
pub fn has_liveness_pass(dialect: Dialect) -> bool {
    matches!(dialect, Dialect::Msl | Dialect::C)
}

/// Lowers the generator's Rust model `src`, named `name` in reports, to `dialect`, or gives
/// what keeps it off that backend. Metal and C run the liveness pass, and atoms the dialect
/// cannot write leave the safety lowering intact, saying why in [`Lowered::live_off`].
/// Metal's and C's text carry the traced successors their counterexample traces are rebuilt
/// from, so a model without the slot functions is refused
pub fn lower_model(src: &str, name: &str, dialect: Dialect) -> Result<Lowered, Blocker> {
    let mut module = lower(src)?;
    let has_pass = has_liveness_pass(dialect);
    let emit = |m: &ir::Module| match dialect {
        Dialect::C => c99::emit(m, c99::Trace::Required),
        d => emit(m, d),
    };
    if !has_pass && module.live != ir::Liveness::Off {
        module.live = ir::Liveness::Unsupported(LiveOff::Backend.why(dialect));
    }
    let mut code = match emit(&module) {
        // atoms the dialect cannot hold, such as a 128-bit value, cost the liveness pass only
        Err(b) if matches!(module.live, ir::Liveness::Lowered(_)) => {
            module.live = ir::Liveness::Unsupported(b.reason);
            emit(&module)?
        }
        r => r?,
    };
    // Metal reconstructs counterexample traces on the GPU, from the slot that built each state
    if dialect == Dialect::Msl {
        code += &msl_trace::traced_successors(&module)?;
    }
    let unsupported = |off: LiveOff| {
        let why = off.why(dialect);
        (Some(off), Some(meta::Liveness::Unsupported(why)))
    };
    let (live_off, liveness) = match &module.live {
        ir::Liveness::Off => (None, None),
        _ if !has_pass => unsupported(LiveOff::Backend),
        ir::Liveness::Unsupported(why) => unsupported(LiveOff::Atoms(why.clone())),
        // the CPU pass checks a SYMMETRY model's initial and `[][A]_v` PROPERTIES (the
        // generator refuses temporal ones) over the reduced graph; the Metal recording keeps
        // every state
        ir::Liveness::Lowered(_) if module.meta.symmetry && dialect == Dialect::Msl => {
            unsupported(LiveOff::Symmetry)
        }
        // the tables serialize as the host reads them
        ir::Liveness::Lowered(l) => match l.meta() {
            Ok(l) => (None, Some(meta::Liveness::Lowered(l))),
            Err(e) => unsupported(LiveOff::Atoms(e)),
        },
    };
    Ok(Lowered {
        code,
        meta: ModelMeta::new(name, &module.meta, liveness),
        live_off,
    })
}

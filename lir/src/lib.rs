//! warpspec-lir: the typed, structured IR between the generator's Rust model and every
//! backend that does not compile Rust
//!
//! The generator writes its model as Rust (gen/src/emit.rs), which the CPU backend and the
//! cuda-oxide kernels compile as is. Backends in other languages read it through this crate:
//! [`rust::lower`] parses the model's device subset into a [`ir::Module`], in which every
//! expression is typed and every integer operation has Rust's release semantics, and
//! [`c::emit`] writes that module in a C-family [`c::Dialect`] (MSL for Metal, CUDA C++ for
//! NVRTC). A backend that needs a new language adds a dialect or an emitter over the IR, not
//! another reading of the Rust. [`interp`] evaluates the IR directly with the same semantics,
//! an oracle to test a backend against
//!
//! Both steps fail with a [`gpu::Blocker`], the structured reason a model cannot run on that
//! GPU backend, which the generator and the CLI extend and report

pub mod c;
pub mod gpu;
pub mod interp;
pub mod ir;
pub mod meta;
mod msl_trace;
pub mod rust;

pub use c::{Dialect, emit};
pub use gpu::Blocker;
pub use meta::ModelMeta;
pub use rust::lower;

/// A model lowered to a dialect, with the facts its host needs
#[derive(Clone, Debug)]
pub struct Lowered {
    pub code: String,
    pub meta: ModelMeta,
}

/// Lowers the generator's Rust model `src`, named `name` in reports, to `dialect`, or gives
/// what keeps it off that backend
pub fn lower_model(src: &str, name: &str, dialect: Dialect) -> Result<Lowered, Blocker> {
    let module = lower(src)?;
    let mut code = emit(&module, dialect)?;
    // Metal reconstructs counterexample traces on the GPU, from the slot that built each state
    if dialect == Dialect::Msl {
        code += &msl_trace::traced_successors(&module)?;
    }
    Ok(Lowered {
        code,
        meta: ModelMeta::new(name, &module.meta),
    })
}

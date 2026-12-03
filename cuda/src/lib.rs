//! The CUDA C++ backend of warpspec: breadth-first model checking on NVIDIA GPUs with no
//! per-spec rustc
//!
//! A model is CUDA C++ (the generator's `--emit-cuda` output, lowered by warpspec-lir) plus
//! [`ModelMeta`], the facts the host needs. [`compile`] puts it together with cu/prelude.cuh
//! and cu/bfs.cuh and compiles that in-process with NVRTC, which [`nvrtc`] loads at run time,
//! caching the PTX on disk; the search drives the kernels through the CUDA driver API, which
//! [`driver`] loads the same way. Nothing of CUDA is linked, so warpspec builds and runs
//! where no toolkit is installed until a check needs the GPU. Where there is a driver but no
//! NVRTC, [`compile_direct`] writes the same kernels as PTX with warpspec-ptx instead, which
//! the driver compiles itself

pub mod compile;
pub mod driver;
// the host memory the spill tier's default --spill-ram is half of, shared with host/
#[rustfmt::skip]
#[path = "../../host/src/memory.rs"]
pub mod memory;
pub mod nvrtc;
pub mod search;
mod spill;

// model/spill.rs reports through crate::eyre
pub(crate) use ::eyre;

// model/cset.rs asks cuda-oxide to unroll its scan; the host only uses its geometry
macro_rules! unroll_full {
    () => {};
}

// the compact visited set the --compact search keeps, shared with host/ and kernels/
// shared files keep host/'s formatting, so rustfmt leaves them to it
#[rustfmt::skip]
#[path = "../../model/cset.rs"]
#[allow(dead_code)]
mod cset;

pub use compile::{CompileError, Compiler, Kernels, compile, compile_direct};
pub use warpspec_lir::meta::{ModelMeta, Stop};

/// Types and helpers every model sees, after `#define WS_W <words>`; `WS_HOST` builds it for
/// a host C++ compiler instead of NVRTC
pub const PRELUDE: &str = include_str!("../cu/prelude.cuh");
/// The BFS kernels, compiled after the model
pub const KERNELS: &str = include_str!("../cu/bfs.cuh");

/// A model ready to compile: its metadata and its CUDA C++
#[derive(Clone, Debug)]
pub struct Model {
    pub meta: ModelMeta,
    pub cu: String,
}

impl Model {
    /// The whole program NVRTC compiles: the word count and seed order, prelude, model and
    /// kernels. Under SYMMETRY the seed kernel inserts Init's states in order (`ws_seed` on one
    /// thread), as TLC keeps the first state Init lists for an orbit
    pub fn source(&self) -> String {
        format!(
            "#define WS_W {}\n#define WS_ORDERED_SEED {}\n{PRELUDE}\n{}\n{KERNELS}",
            self.meta.words,
            u8::from(self.meta.symmetry),
            self.cu
        )
    }
}

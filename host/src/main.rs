//! A runner: the host driver (the `tla_gpu_host` library) with the generated models it was
//! built for. Without the `sweep` feature those are the repository's own (model/gen), which
//! the library lists; with it, the `models!` list in the file `TLA_SWEEP_MODELS` names at
//! build time, which `cargo xtask verify sweep-check` writes for a batch of corpus models and
//! `warpspec check` for the one model it checks. Only this file changes between runners, so
//! a new model recompiles the model and the drivers' instances for it, not the library

#[cfg(not(feature = "sweep"))]
use tla_gpu_host::generated::Models;
#[cfg(feature = "sweep")]
use tla_gpu_host::models;

#[cfg(feature = "sweep")]
include!(env!("TLA_SWEEP_MODELS"));

fn main() -> tla_gpu_host::ModelResult<()> {
    tla_gpu_host::main::<Models>()
}

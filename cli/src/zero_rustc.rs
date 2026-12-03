//! CPU checks with no rustc: the host drivers (`tla_gpu_host`, built into `warpspec` with its
//! `dynamic` feature) run a model whose code Cranelift compiles in-process ([`jit`]) or a C
//! compiler builds into a model library ([`clib`]), both from the warpspec-lir lowering of the
//! generated model
//!
//! `warpspec check` runs the drivers in a child process, `warpspec __runner`, exactly as it
//! runs a runner rustc built: the same command line, JSON on stdout, exit codes and pausing
//! at a checkpoint. Both run the liveness pass the PROPERTIES need, over atoms lowered from
//! the generated model's `live` module. A model no backend here can lower (constructs or
//! liveness atoms the lowering refuses) falls back to that rustc runner

pub mod clib;
pub mod jit;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use color_eyre::eyre::{Result, WrapErr, eyre};
use serde::Deserialize;
use warpspec_lir::ModelMeta;
use warpspec_lir::meta::Liveness;
use warpspec_trace::Layout;

use crate::runner::ZeroModel;

/// What the generator writes beside its C lowering (`--emit-c`): the model's metadata and
/// the layout its states decode by, which the JIT and the model library's glue both read
pub struct Description {
    pub meta: ModelMeta,
    pub layout: Layout,
}

#[derive(Deserialize)]
struct RawDescription {
    #[serde(flatten)]
    meta: ModelMeta,
    layout: Option<Layout>,
    layout_error: Option<String>,
}

impl Description {
    pub fn read(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .wrap_err_with(|| format!("read the model description {}", path.display()))?;
        let raw: RawDescription = serde_json::from_str(&text)
            .wrap_err_with(|| format!("parse the model description {}", path.display()))?;
        let layout = match (raw.layout, raw.layout_error) {
            (Some(l), None) => l,
            (None, Some(e)) => {
                return Err(eyre!(
                    "the generator could not describe the state layout: {e}"
                ));
            }
            _ => {
                return Err(eyre!(
                    "{} holds neither one layout nor one layout error",
                    path.display()
                ));
            }
        };
        if layout.words() != raw.meta.words {
            return Err(eyre!(
                "a {}-word layout for {}-word states",
                layout.words(),
                raw.meta.words
            ));
        }
        if !(1..=tla_gpu_host::model_abi::MAX_WORDS).contains(&raw.meta.words) {
            return Err(eyre!(
                "a state of {} words; the model ABI's drivers take 1 to {}",
                raw.meta.words,
                tla_gpu_host::model_abi::MAX_WORDS
            ));
        }
        // the C lowering refuses atoms it cannot translate, so a description that says so
        // never stands for a model whose liveness checks go unchecked
        if let Some(Liveness::Unsupported(why)) = &raw.meta.liveness {
            return Err(eyre!(
                "the model's liveness atoms did not lower, so only the rustc runner checks its PROPERTIES: {why}"
            ));
        }
        // the runner reads an invariant code's flags at the model ABI's bits
        if raw.meta.inv_eval_error != tla_gpu_host::model_abi::INV_EVAL_ERROR
            || raw.meta.inv_overflow != tla_gpu_host::model_abi::INV_OVERFLOW
        {
            return Err(eyre!(
                "the model's invariant code flags are not the model ABI's"
            ));
        }
        Ok(Self {
            meta: raw.meta,
            layout,
        })
    }
}

/// The model files a zero-rustc check reads, in the model's cache directory
pub struct ModelFiles {
    /// The generated Rust model, which the JIT lowers
    pub rust: PathBuf,
    /// The C library source the generator lowered it to
    pub c: PathBuf,
    /// The description beside it
    pub description: PathBuf,
    /// The IR the generator wrote the C from, which the JIT loads rather than lowering the
    /// Rust model again; a generator that writes none leaves the JIT to lower it
    pub lir: PathBuf,
}

impl ModelFiles {
    /// The files as the generator writes them, side by side in `dir`
    pub fn in_dir(dir: &Path) -> Self {
        Self {
            rust: dir.join("model.rs"),
            c: dir.join("model.c"),
            description: dir.join("model.json"),
            lir: dir.join("model.lir"),
        }
    }

    /// The files as the cache keeps them: the model in its directory, and the lowering with
    /// what was built from it under `zero/` and the lowering's hash `lowered`
    pub fn cached(model_dir: &Path, lowered: &str) -> Self {
        let dir = model_dir
            .join("zero")
            .join(&lowered[..lowered.len().min(20)]);
        Self {
            rust: model_dir.join("model.rs"),
            c: dir.join("model.c"),
            description: dir.join("model.json"),
            lir: dir.join("model.lir"),
        }
    }

    /// The IR beside `description`, where the generator writes it
    pub fn lir_of(description: &Path) -> PathBuf {
        description.with_extension("lir")
    }

    /// Whether the C lowering and its description are here and are the pair hashed as
    /// `lowered`: a pair replaced or mixed with another lowering's (a safety-only `model.c`
    /// beside a description with liveness checks, say) never stands in for it
    pub fn holds(&self, lowered: &str) -> bool {
        self.c.is_file()
            && self.description.is_file()
            && crate::generator::lowering_hash(&self.c, &self.description)
                .is_ok_and(|h| h == lowered)
    }

    /// The directory of the lowering, where the JIT's verification and the C library go
    pub fn lowering_dir(&self) -> &Path {
        self.c
            .parent()
            .expect("the lowering is a file in a directory")
    }
}

/// A runner process with no models compiled in: `warpspec __runner` runs installed models only
pub struct NoModels;

impl tla_gpu_host::Registry for NoModels {
    const NAMES: &'static [&'static str] = &[];

    fn with<F: tla_gpu_host::WithModel>(name: &str, _: F) -> Result<F::Out> {
        Err(tla_gpu_host::generated::unknown_model(name, Self::NAMES))
    }
}

/// `warpspec __runner [--model MODEL (--description JSON | --library LIB)] -- ARGS`: the host
/// drivers in this process, run as a runner rustc built would be with ARGS, over the model
/// the JIT compiles from the generated MODEL described by JSON, or the C model library LIB
/// lowered from MODEL. Either is named by MODEL's source, so a checkpoint resumes under any
/// CPU backend. Errors print as a runner's do, so `warpspec check` reads them the same way
pub fn runner_main(installed: Option<ZeroModel>, args: Vec<OsString>) -> ExitCode {
    let run = || -> Result<()> {
        color_eyre::install()?;
        match &installed {
            Some(ZeroModel::Jit { model, description }) => jit::install(model, description)?,
            Some(ZeroModel::Library { model, library }) => {
                let src = std::fs::read(model)
                    .wrap_err_with(|| format!("read the generated model {}", model.display()))?;
                tla_gpu_host::model_abi::load_generated(library, Vec::leak(src))?;
            }
            None => {}
        }
        let argv = std::iter::once(OsString::from("warpspec-runner")).chain(args);
        tla_gpu_host::main_from::<NoModels, _, _>(argv)
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // as a `fn main() -> Result` runner prints its error
            eprintln!("Error: {e:?}");
            ExitCode::from(1)
        }
    }
}

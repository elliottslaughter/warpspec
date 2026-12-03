//! The model library a C compiler builds from the generator's C lowering, cached beside the
//! model it was built from, so a warm check compiles nothing

use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::cache::{self, Cache};
use crate::cc_toolchain::{self, CCompiler, Consent, Unavailable};

/// A model library ready to load
#[derive(Debug)]
pub struct Library {
    pub path: PathBuf,
    pub cached: bool,
    /// Time spent finding a compiler and compiling; zero on a cache hit
    pub seconds: f64,
}

/// Why no model library was built
#[derive(Debug)]
pub enum Error {
    /// No C compiler was found or allowed to be installed
    NoCompiler(Unavailable),
    /// The compiler refused the source, or the library could not be stored
    Build(String),
}

impl From<String> for Error {
    fn from(e: String) -> Self {
        Error::Build(e)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NoCompiler(u) => write!(f, "{u}"),
            Error::Build(e) => f.write_str(e),
        }
    }
}

/// The library for the C source `src` in `dir`, compiled unless `dir` holds it already
///
/// The library is named by the source's hash: the model directory is keyed by the Rust
/// model, and a newer `warpspec` may lower that same model to different C
pub fn ensure(
    cache: &Cache,
    dir: &Path,
    src: &Path,
    consent: Consent,
    progress: bool,
) -> Result<Library, Error> {
    let hash = cc_toolchain::sha256_file(src)?;
    let lib = dir.join(cc_toolchain::shared_library_name(&format!(
        "model-{}",
        &hash[..16]
    )));
    if lib.is_file() {
        return Ok(Library {
            path: lib,
            cached: true,
            seconds: 0.0,
        });
    }
    let start = Instant::now();
    let cc: CCompiler = cc_toolchain::discover(&cache.root, consent).map_err(Error::NoCompiler)?;
    if progress {
        eprintln!(
            "warpspec: compiling the model library with {}",
            cc.display()
        );
    }
    let scratch = cache
        .scratch("clib")
        .map_err(|e| Error::Build(format!("{e:#}")))?;
    let built = scratch
        .path()
        .join(cc_toolchain::shared_library_name("model"));
    cc.compile_shared(src, &[], &built).map_err(Error::Build)?;
    cache::copy_atomic(&built, &lib).map_err(|e| Error::Build(format!("{e:#}")))?;
    Ok(Library {
        path: lib,
        cached: false,
        seconds: start.elapsed().as_secs_f64(),
    })
}

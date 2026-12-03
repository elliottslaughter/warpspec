//! The model library a C compiler builds from the generator's C lowering, cached beside the
//! model it was built from, so a warm check compiles nothing

use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::cache::{self, Cache};
use crate::cc_toolchain::{self, CCompiler, Unavailable};
use crate::download::sha256_file;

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
    /// No C compiler was found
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
/// The library is named by the target architecture and the source's hash: the model
/// directory is keyed by the Rust model, a newer `warpspec` may lower that same model to
/// different C, and native/Rosetta macOS builds share the same cache directory
pub fn ensure(cache: &Cache, dir: &Path, src: &Path, progress: bool) -> Result<Library, Error> {
    // its C code skips the checks, so the compiler would refuse it; say why instead
    if std::fs::read_to_string(src)
        .is_ok_and(|c| c.contains(warpspec_lir::cabi::PRUNED_CHECKS_ERROR))
    {
        return Err(Error::Build(
            "the model checks the states CONSTRAINT or ACTION_CONSTRAINT prunes, which the C model library skips; --cpu-backend jit or rustc checks it".into(),
        ));
    }
    let hash = sha256_file(src)?;
    let lib = dir.join(cached_library_name(std::env::consts::ARCH, &hash));
    if lib.is_file() {
        return Ok(Library {
            path: lib,
            cached: true,
            seconds: 0.0,
        });
    }
    let start = Instant::now();
    let cc: CCompiler = cc_toolchain::discover(&cache.root).map_err(Error::NoCompiler)?;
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

fn cached_library_name(arch: &str, hash: &str) -> String {
    cc_toolchain::shared_library_name(&format!("model-{arch}-{}", &hash[..16]))
}

#[cfg(test)]
mod tests {
    use super::cached_library_name;

    #[test]
    fn library_cache_name_separates_architectures() {
        let hash = "0123456789abcdef0123456789abcdef";
        let arm = cached_library_name("aarch64", hash);
        let x64 = cached_library_name("x86_64", hash);
        assert_ne!(arm, x64);
        assert!(arm.contains("aarch64-0123456789abcdef"), "{arm}");
        assert!(x64.contains("x86_64-0123456789abcdef"), "{x64}");
    }
}

//! NVRTC, CUDA's runtime compiler, loaded from its shared library when first needed, so
//! warpspec links nothing of CUDA and runs where no toolkit is installed until a `--gpu`
//! check compiles a model
//!
//! Only the stable C entry points are used (create, compile, log, PTX, CUBIN), which every
//! NVRTC since CUDA 11 exports under the same names; the library's file name carries its
//! major version, so the loader tries the versions it knows from newest
//!
//! What one compile yields depends on the architecture option. Measured with NVRTC 12.8 and
//! 13.2: `--gpu-architecture=compute_XX` (virtual) yields PTX only, `nvrtcGetCUBINSize`
//! reporting 0; `--gpu-architecture=sm_XX` (real) yields both the CUBIN and the PTX it was
//! assembled from, from the same `nvrtcCompileProgram`. Older NVRTCs are not known to return
//! PTX for a real architecture, so [`Compiled`] keeps both optional and holds at least one

use std::ffi::{CStr, CString, OsString, c_char, c_int, c_void};
use std::fmt;
use std::path::{Path, PathBuf};

use libloading::{Library, Symbol};

type Program = *mut c_void;
type Status = c_int;

/// Why NVRTC could not compile a program, or could not be used at all
#[derive(Debug)]
pub enum NvrtcError {
    /// No NVRTC library loaded; each candidate tried and why it failed
    Missing(Vec<String>),
    /// The library lacks an entry point
    Symbol(String),
    /// An NVRTC call failed outside compilation
    Call { call: &'static str, status: String },
    /// The program did not compile; NVRTC's log says why
    Compile { log: String },
    /// The program compiled but NVRTC returned neither PTX nor CUBIN
    NoOutput,
}

impl fmt::Display for NvrtcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(tried) => write!(
                f,
                "could not load NVRTC, CUDA's runtime compiler, which --gpu needs to compile the \
                 model; install the CUDA toolkit (12 or newer) or set WARPSPEC_NVRTC to the \
                 library's path. Tried:\n  {}",
                tried.join("\n  ")
            ),
            Self::Symbol(s) => write!(f, "the NVRTC library has no {s}"),
            Self::Call { call, status } => write!(f, "{call}: {status}"),
            Self::Compile { log } => write!(f, "NVRTC could not compile the model:\n{log}"),
            Self::NoOutput => write!(
                f,
                "NVRTC compiled the model but returned neither PTX nor CUBIN"
            ),
        }
    }
}

impl std::error::Error for NvrtcError {}

/// A loaded NVRTC
pub struct Nvrtc {
    lib: Library,
    /// The library's file, for reports and the cache key
    pub path: String,
    /// NVRTC's own version, major and minor
    pub version: (i32, i32),
}

/// A compiled program: the PTX, the CUBIN or both, never neither
pub struct Compiled {
    /// The PTX, for any architecture with NVRTC 12.8 and newer
    pub ptx: Option<String>,
    /// The CUBIN, an ELF image, when the options name a real architecture (`sm_XX`)
    pub cubin: Option<Vec<u8>>,
    /// NVRTC's warnings, empty when there were none
    pub log: String,
}

/// The libraries to try: an explicit WARPSPEC_NVRTC alone, else every version in the toolkit
/// CUDA_HOME or CUDA_PATH names, newest first, before any other install, then each version in
/// the default install and on the loader's search path
fn candidates() -> Vec<PathBuf> {
    candidates_in(|v| std::env::var_os(v))
}

fn candidates_in(env: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let var = |v: &str| env(v).filter(|p| !p.is_empty());
    if let Some(p) = var("WARPSPEC_NVRTC") {
        return vec![PathBuf::from(p)];
    }
    let names: &[&str] = if cfg!(windows) {
        &[
            "nvrtc64_130_0.dll",
            "nvrtc64_120_0.dll",
            "nvrtc64_112_0.dll",
        ]
    } else {
        &[
            "libnvrtc.so.13",
            "libnvrtc.so.12",
            "libnvrtc.so.11.2",
            "libnvrtc.so",
        ]
    };
    let mut out = Vec::new();
    // the toolkit the user picked comes first whatever its version, since a newer NVRTC
    // elsewhere may have dropped the GPU's architecture
    for v in ["CUDA_HOME", "CUDA_PATH"] {
        if let Some(home) = var(v) {
            let home = PathBuf::from(home);
            let dirs = if cfg!(windows) {
                // CUDA 13 keeps its DLLs in bin\x64, earlier toolkits in bin
                vec![home.join("bin").join("x64"), home.join("bin")]
            } else {
                vec![
                    home.join("lib64"),
                    home.join("targets/x86_64-linux/lib"),
                    home.join("targets/sbsa-linux/lib"),
                ]
            };
            for d in dirs {
                out.extend(names.iter().map(|n| d.join(n)));
            }
        }
    }
    let defaults: &[&str] = if cfg!(windows) {
        &[]
    } else {
        &[
            "/usr/local/cuda/lib64",
            "/usr/local/cuda/targets/x86_64-linux/lib",
        ]
    };
    for name in names {
        out.extend(defaults.iter().map(|d| Path::new(d).join(name)));
        out.push(PathBuf::from(name));
    }
    out
}

macro_rules! sym {
    ($lib:expr, $name:literal, $t:ty) => {{
        // SAFETY: the type is the entry point's C signature from nvrtc.h
        let s: Symbol<$t> = unsafe { $lib.get(concat!($name, "\0").as_bytes()) }
            .map_err(|_| NvrtcError::Symbol($name.to_string()))?;
        s
    }};
}

type CreateFn = unsafe extern "C" fn(
    *mut Program,
    *const c_char,
    *const c_char,
    c_int,
    *const *const c_char,
    *const *const c_char,
) -> Status;
type CompileFn = unsafe extern "C" fn(Program, c_int, *const *const c_char) -> Status;
type SizeFn = unsafe extern "C" fn(Program, *mut usize) -> Status;
type BytesFn = unsafe extern "C" fn(Program, *mut c_char) -> Status;
type DestroyFn = unsafe extern "C" fn(*mut Program) -> Status;
type ErrorFn = unsafe extern "C" fn(Status) -> *const c_char;
type VersionFn = unsafe extern "C" fn(*mut c_int, *mut c_int) -> Status;
type CountFn = unsafe extern "C" fn(*mut c_int) -> Status;
type ArchsFn = unsafe extern "C" fn(*mut c_int) -> Status;

impl Nvrtc {
    /// The first NVRTC library that loads
    pub fn load() -> Result<Self, NvrtcError> {
        let mut tried = Vec::new();
        for path in candidates() {
            // SAFETY: loading NVRTC runs only its own initializers
            match unsafe { Library::new(&path) } {
                Ok(lib) => {
                    let mut n = Self {
                        lib,
                        path: path.display().to_string(),
                        version: (0, 0),
                    };
                    let (mut major, mut minor) = (0, 0);
                    let version = sym!(n.lib, "nvrtcVersion", VersionFn);
                    // SAFETY: two valid out pointers
                    n.check("nvrtcVersion", unsafe { version(&mut major, &mut minor) })?;
                    n.version = (major, minor);
                    return Ok(n);
                }
                Err(e) => tried.push(format!("{}: {e}", path.display())),
            }
        }
        Err(NvrtcError::Missing(tried))
    }

    /// The architectures this NVRTC compiles for, as compute capabilities such as 120 for
    /// sm_120, in increasing order. Each CUDA release drops the oldest, so a toolkit newer than
    /// the GPU may not support it
    pub fn supported_archs(&self) -> Result<Vec<u32>, NvrtcError> {
        let count = sym!(self.lib, "nvrtcGetNumSupportedArchs", CountFn);
        let archs = sym!(self.lib, "nvrtcGetSupportedArchs", ArchsFn);
        let mut n: c_int = 0;
        // SAFETY: a valid out pointer
        self.check("nvrtcGetNumSupportedArchs", unsafe { count(&mut n) })?;
        let mut out = vec![0 as c_int; usize::try_from(n).unwrap_or(0)];
        if !out.is_empty() {
            // SAFETY: out holds the n entries NVRTC reported
            self.check("nvrtcGetSupportedArchs", unsafe { archs(out.as_mut_ptr()) })?;
        }
        let mut out: Vec<u32> = out
            .into_iter()
            .filter_map(|a| u32::try_from(a).ok())
            .collect();
        out.sort_unstable();
        Ok(out)
    }

    fn status(&self, s: Status) -> String {
        let Ok(text) = (|| -> Result<String, NvrtcError> {
            let f = sym!(self.lib, "nvrtcGetErrorString", ErrorFn);
            // SAFETY: NVRTC returns a static string for any status
            let p = unsafe { f(s) };
            Ok(if p.is_null() {
                format!("status {s}")
            } else {
                // SAFETY: a NUL-terminated static string
                unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
            })
        })() else {
            return format!("status {s}");
        };
        text
    }

    fn check(&self, call: &'static str, s: Status) -> Result<(), NvrtcError> {
        if s == 0 {
            Ok(())
        } else {
            Err(NvrtcError::Call {
                call,
                status: self.status(s),
            })
        }
    }

    /// Compiles the CUDA C++ program `src` (named `name` in diagnostics) with `options`;
    /// a real architecture (`--gpu-architecture=sm_XX`) also yields the CUBIN
    pub fn compile(
        &self,
        src: &str,
        name: &str,
        options: &[String],
    ) -> Result<Compiled, NvrtcError> {
        let create = sym!(self.lib, "nvrtcCreateProgram", CreateFn);
        let compile = sym!(self.lib, "nvrtcCompileProgram", CompileFn);
        let log_size = sym!(self.lib, "nvrtcGetProgramLogSize", SizeFn);
        let log_bytes = sym!(self.lib, "nvrtcGetProgramLog", BytesFn);
        let ptx_size = sym!(self.lib, "nvrtcGetPTXSize", SizeFn);
        let ptx_bytes = sym!(self.lib, "nvrtcGetPTX", BytesFn);
        let destroy = sym!(self.lib, "nvrtcDestroyProgram", DestroyFn);
        // resolved here rather than at load, so an NVRTC without CUBIN output still yields PTX
        let cubin_fns = (|| -> Result<_, NvrtcError> {
            Ok((
                sym!(self.lib, "nvrtcGetCUBINSize", SizeFn),
                sym!(self.lib, "nvrtcGetCUBIN", BytesFn),
            ))
        })()
        .ok();

        let nul = |s: &str| {
            CString::new(s).map_err(|_| NvrtcError::Call {
                call: "nvrtcCreateProgram",
                status: "a NUL byte in the source or an option".into(),
            })
        };
        let (src, name) = (nul(src)?, nul(name)?);
        let opts = options
            .iter()
            .map(|o| nul(o))
            .collect::<Result<Vec<_>, _>>()?;
        let ptrs: Vec<*const c_char> = opts.iter().map(|o| o.as_ptr()).collect();

        let mut prog: Program = std::ptr::null_mut();
        // SAFETY: valid NUL-terminated strings, no headers
        self.check("nvrtcCreateProgram", unsafe {
            create(
                &mut prog,
                src.as_ptr(),
                name.as_ptr(),
                0,
                std::ptr::null(),
                std::ptr::null(),
            )
        })?;
        // the whole output buffer, or None when NVRTC has none of this kind
        let read = |size: &Symbol<SizeFn>,
                    bytes: &Symbol<BytesFn>,
                    call|
         -> Result<Option<Vec<u8>>, NvrtcError> {
            let mut n = 0usize;
            // SAFETY: prog is live; n is a valid out pointer
            self.check(call, unsafe { size(prog, &mut n) })?;
            if n == 0 {
                return Ok(None);
            }
            let mut buf = vec![0u8; n];
            // SAFETY: buf holds the n bytes NVRTC reported
            self.check(call, unsafe { bytes(prog, buf.as_mut_ptr().cast()) })?;
            Ok(Some(buf))
        };
        // NVRTC's text outputs end in a NUL its sizes count
        let text = |buf: Vec<u8>| {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            String::from_utf8_lossy(&buf[..end]).into_owned()
        };
        // SAFETY: prog is live; ptrs holds ptrs.len() option strings
        let status = unsafe { compile(prog, ptrs.len() as c_int, ptrs.as_ptr()) };
        let log = read(&log_size, &log_bytes, "nvrtcGetProgramLog")
            .map(|l| l.map(text).unwrap_or_default());
        let result = if status == 0 {
            // a PTX or CUBIN getter failing means that kind is absent, not that compiling failed
            let ptx = read(&ptx_size, &ptx_bytes, "nvrtcGetPTX")
                .ok()
                .flatten()
                .map(text);
            let cubin = cubin_fns
                .as_ref()
                .and_then(|(size, bytes)| read(size, bytes, "nvrtcGetCUBIN").ok().flatten());
            if ptx.is_none() && cubin.is_none() {
                Err(NvrtcError::NoOutput)
            } else {
                Ok(Compiled {
                    ptx,
                    cubin,
                    log: log.unwrap_or_default().trim().to_string(),
                })
            }
        } else {
            Err(NvrtcError::Compile {
                log: log.unwrap_or_else(|e| e.to_string()),
            })
        };
        // SAFETY: prog came from nvrtcCreateProgram and is destroyed once
        unsafe { destroy(&mut prog) };
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chosen_toolkit_comes_before_newer_installs() {
        let env = |v: &str| (v == "CUDA_HOME").then(|| OsString::from("/opt/cuda-12"));
        let c = candidates_in(env);
        let at = |p: &str| c.iter().position(|x| x == Path::new(p));
        if cfg!(windows) {
            assert_eq!(c[0], Path::new("/opt/cuda-12/bin/x64/nvrtc64_130_0.dll"));
        } else {
            let chosen = at("/opt/cuda-12/lib64/libnvrtc.so.12").unwrap();
            let newer = at("/usr/local/cuda/lib64/libnvrtc.so.13").unwrap();
            assert!(chosen < newer, "{c:?}");
            assert_eq!(c[0], Path::new("/opt/cuda-12/lib64/libnvrtc.so.13"));
        }
        let only =
            candidates_in(|v| (v == "WARPSPEC_NVRTC").then(|| OsString::from("/x/nvrtc.so")));
        assert_eq!(only, vec![PathBuf::from("/x/nvrtc.so")]);
    }
}

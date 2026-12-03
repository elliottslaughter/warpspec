//! Which compiler turns a model into the code a CPU check runs: Cranelift in-process, a C
//! compiler, or rustc. `--cpu-backend` picks one, else `WARPSPEC_CPU_BACKEND`, else `auto`

use std::fmt;

/// The CPU backend a check asks for
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum CpuBackendChoice {
    /// Cranelift when the model lowers to warpspec-lir, else rustc
    Auto,
    /// Cranelift only: refuses a model it cannot compile
    Jit,
    /// A C compiler only: refuses a model it cannot lower, or a machine with no C compiler
    C,
    /// The rustc runner, as every check ran before the zero-rustc backends
    Rustc,
}

/// The variable that picks the CPU backend when `--cpu-backend` does not
pub const ENV: &str = "WARPSPEC_CPU_BACKEND";

impl CpuBackendChoice {
    /// The flag's choice, else the variable's, else `Auto`; a variable naming no backend is
    /// an error rather than silently `Auto`
    pub fn resolve(flag: Option<Self>, env: Option<&str>) -> Result<Self, String> {
        if let Some(c) = flag {
            return Ok(c);
        }
        match env.map(|v| v.trim().to_ascii_lowercase()) {
            None => Ok(Self::Auto),
            Some(v) if v.is_empty() => Ok(Self::Auto),
            Some(v) => match v.as_str() {
                "auto" => Ok(Self::Auto),
                "jit" | "cranelift" => Ok(Self::Jit),
                "c" | "cc" => Ok(Self::C),
                "rustc" | "rust" => Ok(Self::Rustc),
                _ => Err(format!(
                    "{ENV}={v} names no CPU backend; use auto, jit, c or rustc"
                )),
            },
        }
    }

    /// Whether the check lowers the model for a zero-rustc backend
    pub fn wants_lowering(self) -> bool {
        self != Self::Rustc
    }
}

/// The CPU backend a check ran on
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CpuBackend {
    Jit,
    C,
    Rustc,
}

impl CpuBackend {
    /// The report's name for it
    pub fn name(self) -> &'static str {
        match self {
            Self::Jit => "jit",
            Self::C => "c",
            Self::Rustc => "rustc",
        }
    }
}

impl fmt::Display for CpuBackend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Jit => "Cranelift JIT",
            Self::C => "C model library",
            Self::Rustc => "rustc runner",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flag_beats_the_variable_and_a_bad_variable_is_refused() {
        use CpuBackendChoice as C;
        assert_eq!(C::resolve(Some(C::Rustc), Some("jit")), Ok(C::Rustc));
        assert_eq!(C::resolve(None, Some(" JIT ")), Ok(C::Jit));
        assert_eq!(C::resolve(None, Some("c")), Ok(C::C));
        assert_eq!(C::resolve(None, Some("")), Ok(C::Auto));
        assert_eq!(C::resolve(None, None), Ok(C::Auto));
        let e = C::resolve(None, Some("llvm")).unwrap_err();
        assert!(e.contains("WARPSPEC_CPU_BACKEND=llvm"), "{e}");
    }
}

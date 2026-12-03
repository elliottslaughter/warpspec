//! Choosing between the CPU and GPU drivers, and finding what a GPU run needs: on macOS a
//! Metal device, which needs nothing more; elsewhere an NVIDIA GPU, and cuda-oxide at the
//! pinned revision to compile the model's kernels to PTX

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::outcome::{Stop, StopKind};

/// The cuda-rust revision kernels/ builds against (scripts/env.sh)
pub const OXIDE_REPO: &str = "https://github.com/NVIDIA/cuda-rust.git";
pub const OXIDE_REV: &str = "8d825486993f806903d8968232214ddafa8ed7da";
/// The toolchain kernels/rust-toolchain.toml pins
pub const OXIDE_TOOLCHAIN: &str = "1.99.1";

/// What the user asked for
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackendChoice {
    /// The GPU when one and the toolchain are present, else the CPU
    Auto,
    Cpu,
    Gpu,
}

impl BackendChoice {
    pub fn from_flags(cpu: bool, gpu: bool) -> Self {
        match (cpu, gpu) {
            (true, _) => Self::Cpu,
            (_, true) => Self::Gpu,
            _ => Self::Auto,
        }
    }
}

/// The backend a check runs on
#[derive(Clone, Debug)]
pub enum Backend {
    Cpu,
    Gpu(GpuToolchain),
    /// Apple silicon through Metal, on the named device
    #[cfg(all(feature = "metal", target_os = "macos"))]
    Metal(String),
}

/// Everything a GPU run needs, found on this machine
#[derive(Clone, Debug)]
pub struct GpuToolchain {
    pub device: String,
    /// The PTX target, such as `sm_120`
    pub arch: String,
    /// `CARGO_HOME` holding the pinned `cargo-oxide`, when `cargo xtask build install-oxide` put
    /// it in its own home; `None` uses the one on PATH
    pub cargo_home: Option<PathBuf>,
    /// The toolchain's own `llc`, so a stray one on PATH cannot change codegen
    pub llc: PathBuf,
    pub cuda_home: PathBuf,
}

/// The one-line setup hint for a missing GPU piece
pub fn setup_hint() -> String {
    format!(
        "GPU runs need an NVIDIA driver (nvidia-smi), a CUDA toolkit, Rust {OXIDE_TOOLCHAIN} with rust-src, rustc-dev and llvm-tools, and cargo-oxide at {OXIDE_REPO}@{}: run `cargo xtask build install-oxide` from a warpspec checkout, or pass --cpu",
        &OXIDE_REV[..12]
    )
}

impl Backend {
    /// Resolves `choice`; `Auto` without a usable GPU picks the CPU and returns why as a note.
    /// A build with the Metal backend (macOS) uses Metal as its GPU
    pub fn resolve(choice: BackendChoice) -> Result<(Self, Option<String>), Stop> {
        #[cfg(all(feature = "metal", target_os = "macos"))]
        {
            return match (choice, crate::metal::detect()) {
                (BackendChoice::Cpu, _) => Ok((Self::Cpu, None)),
                (_, Ok(device)) => Ok((Self::Metal(device), None)),
                (BackendChoice::Gpu, Err(missing)) => Err(Stop::new(
                    StopKind::GpuUnavailable,
                    format!("--gpu: {missing}"),
                )
                .with_hint("pass --cpu")),
                (BackendChoice::Auto, Err(missing)) => Ok((
                    Self::Cpu,
                    Some(format!(
                        "checking on the CPU: {missing} (--cpu skips this probe, --gpu requires the GPU)"
                    )),
                )),
            };
        }
        #[allow(unreachable_code)]
        match choice {
            BackendChoice::Cpu => Ok((Self::Cpu, None)),
            BackendChoice::Gpu => match detect_gpu() {
                Ok(tc) => Ok((Self::Gpu(tc), None)),
                Err(missing) => Err(Stop::new(
                    StopKind::GpuUnavailable,
                    format!("--gpu: {missing}"),
                )
                .with_hint(setup_hint())),
            },
            BackendChoice::Auto => match detect_gpu() {
                Ok(tc) => Ok((Self::Gpu(tc), None)),
                Err(missing) => Ok((
                    Self::Cpu,
                    Some(format!(
                        "checking on the CPU: {missing} (--cpu skips this probe, --gpu requires the GPU)"
                    )),
                )),
            },
        }
    }

    /// Whether this is the Metal backend, which only a Metal build has
    pub fn is_metal(&self) -> bool {
        #[cfg(all(feature = "metal", target_os = "macos"))]
        return matches!(self, Self::Metal(_));
        #[cfg(not(all(feature = "metal", target_os = "macos")))]
        return false;
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Gpu(_) => "gpu",
            #[cfg(all(feature = "metal", target_os = "macos"))]
            Self::Metal(_) => "metal",
        }
    }
}

/// The GPU toolchain, or what is missing from it
pub fn detect_gpu() -> Result<GpuToolchain, String> {
    // WARPSPEC_NO_GPU forces the CPU, for tests and for machines whose GPU is busy
    if std::env::var_os("WARPSPEC_NO_GPU").is_some_and(|v| !v.is_empty()) {
        return Err("WARPSPEC_NO_GPU is set".to_string());
    }
    // the GPU path (cuda-oxide, the CUDA toolkit layout, cargo-oxide's home) is built and
    // tested on Linux only, so Windows checks on the CPU rather than probing for it
    if cfg!(windows) {
        return Err("GPU checks are not supported on Windows".to_string());
    }

    // WARPSPEC_ARCH builds for that arch without probing a GPU, so a machine without one can
    // compile a model's kernels (`--build-only`) ahead of the run on the GPU machine
    let (device, arch) = match std::env::var("WARPSPEC_ARCH")
        .ok()
        .filter(|v| !v.is_empty())
    {
        Some(arch) => {
            if !(arch.starts_with("sm_")
                && arch.len() > 3
                && arch[3..].chars().all(|c| c.is_ascii_digit()))
            {
                return Err(format!(
                    "WARPSPEC_ARCH={arch} is not a PTX target such as sm_120"
                ));
            }
            ("GPU not probed (WARPSPEC_ARCH)".to_string(), arch)
        }
        None => probe_gpu()?,
    };

    let cargo_home = oxide_home();
    let on_path = which("cargo-oxide");
    if cargo_home.is_none() && on_path.is_none() {
        return Err("cargo-oxide is not installed".to_string());
    }

    let sysroot = Command::new("rustc")
        .arg(format!("+{OXIDE_TOOLCHAIN}"))
        .args(["--print", "sysroot"])
        .env_remove("RUSTUP_TOOLCHAIN")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
        .ok_or_else(|| format!("Rust {OXIDE_TOOLCHAIN} is not installed"))?;
    let host = Command::new("rustc")
        .arg(format!("+{OXIDE_TOOLCHAIN}"))
        .arg("-vV")
        .env_remove("RUSTUP_TOOLCHAIN")
        .output()
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .find_map(|l| l.strip_prefix("host: ").map(str::to_string))
        })
        .ok_or_else(|| format!("rustc +{OXIDE_TOOLCHAIN} reports no host triple"))?;
    let llc = sysroot.join("lib/rustlib").join(host).join("bin/llc");
    if !llc.is_file() {
        return Err(format!(
            "no llc for Rust {OXIDE_TOOLCHAIN} (rustup component add llvm-tools --toolchain {OXIDE_TOOLCHAIN})"
        ));
    }

    let cuda_home = std::env::var_os("CUDA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/local/cuda"));
    if !cuda_home.join("nvvm/libdevice/libdevice.10.bc").is_file() {
        return Err(format!(
            "no CUDA toolkit at {} (set CUDA_HOME)",
            cuda_home.display()
        ));
    }

    Ok(GpuToolchain {
        device,
        arch,
        cargo_home,
        llc,
        cuda_home,
    })
}

/// The GPU's name and PTX target, from nvidia-smi
fn probe_gpu() -> Result<(String, String), String> {
    let smi = Command::new("nvidia-smi")
        .args(["--query-gpu=name,compute_cap", "--format=csv,noheader"])
        .output();
    match smi {
        Ok(o) if o.status.success() => gpu_target(&String::from_utf8_lossy(&o.stdout)),
        Ok(_) => Err("no NVIDIA GPU found (nvidia-smi cannot reach a driver)".to_string()),
        Err(_) => Err("no NVIDIA GPU found (nvidia-smi is not installed)".to_string()),
    }
}

/// The device and PTX target from nvidia-smi's `name, compute_cap` rows. The runner uses
/// CUDA device 0, whose nvidia-smi row depends on CUDA_VISIBLE_DEVICES and
/// CUDA_DEVICE_ORDER, so GPUs of different architectures need WARPSPEC_ARCH
fn gpu_target(rows: &str) -> Result<(String, String), String> {
    let gpus = rows
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| {
            l.rsplit_once(", ")
                .map(|(name, cap)| {
                    (
                        name.trim().to_string(),
                        format!("sm_{}", cap.trim().replace('.', "")),
                    )
                })
                .ok_or_else(|| format!("unexpected nvidia-smi output {l:?}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let Some((device, arch)) = gpus.first().cloned() else {
        return Err("no NVIDIA GPU found (nvidia-smi lists none)".to_string());
    };
    if let Some((_, other)) = gpus.iter().find(|(_, a)| *a != arch) {
        return Err(format!(
            "GPUs of different architectures ({arch}, {other}): set WARPSPEC_ARCH to the one CUDA device 0 is"
        ));
    }

    Ok((device, arch))
}

/// The `CARGO_HOME` scripts/install-oxide.sh installs cargo-oxide into, when its stamp
/// names the pinned revision
fn oxide_home() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    let dir = Path::new(&home)
        .join(".cache/tla-gpu")
        .join(format!("cargo-oxide-{}", &OXIDE_REV[..12]));
    let stamp = std::fs::read_to_string(dir.join("cargo-oxide.rev")).ok()?;
    (stamp.trim() == format!("{OXIDE_REPO} {OXIDE_REV}") && dir.join("bin/cargo-oxide").is_file())
        .then_some(dir)
}

fn which(name: &str) -> Option<PathBuf> {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|d| d.join(&file))
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_target_needs_one_architecture() {
        assert_eq!(
            gpu_target("NVIDIA GeForce RTX 5090, 12.0\nNVIDIA GeForce RTX 5090, 12.0\n"),
            Ok(("NVIDIA GeForce RTX 5090".to_string(), "sm_120".to_string()))
        );
        let mixed = gpu_target("NVIDIA GeForce RTX 5090, 12.0\nNVIDIA A100-SXM4-80GB, 8.0\n")
            .expect_err("mixed architectures are ambiguous");
        assert!(mixed.contains("sm_120, sm_80"), "{mixed}");
        assert!(gpu_target("").is_err());
    }
}

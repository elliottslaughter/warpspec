//! Choosing between the CPU and GPU drivers, and finding what a GPU run needs: on macOS a
//! Metal device, which needs nothing more; elsewhere an NVIDIA GPU and NVRTC, CUDA's runtime
//! compiler, which compiles the model's CUDA C++ in this process. Where the driver is
//! present but NVRTC is not (and none is installed), warpspec-ptx writes the kernels as PTX
//! itself, which the driver compiles: slower kernels, but no download.
//! `WARPSPEC_CUDA_BACKEND=ptx` picks that path outright, and `WARPSPEC_CUDA_BACKEND=oxide`
//! builds the model's Rust kernels with cuda-oxide at the pinned revision instead, the older
//! path kept to compare against

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use warpspec_cuda::nvrtc::Nvrtc;
use warpspec_lir::gpu::{Blocker, Kind, SubjectKind};

use crate::download::Consent;
use crate::eligibility::Gpu;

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

/// Everything a CUDA run needs, found on this machine
#[derive(Clone, Debug)]
pub struct GpuToolchain {
    pub device: String,
    /// The PTX target, such as `sm_120`
    pub arch: String,
    pub build: CudaBuild,
}

/// How a CUDA check compiles the model's kernels
#[derive(Clone, Debug)]
pub enum CudaBuild {
    /// The model lowered to CUDA C++ and compiled in this process by the NVRTC found
    Nvrtc(Arc<Nvrtc>),
    /// The model's kernels written as PTX by warpspec-ptx, which the driver compiles
    Ptx(DirectPtx),
    /// The model's Rust kernels built by cuda-oxide into a per-spec runner
    Oxide(Oxide),
}

/// Why a CUDA check writes its kernels as PTX itself
#[derive(Clone, Debug)]
pub enum DirectPtx {
    /// `WARPSPEC_CUDA_BACKEND=ptx`
    Chosen,
    /// No NVRTC was found or installed, for the reason given, and the driver is here (or
    /// `WARPSPEC_ARCH` names the target, for a build ahead of the run)
    Fallback(Blocker),
}

/// The note a check that fell back on the direct PTX emitter carries
pub const PTX_FALLBACK_NOTE: &str = "compiled with the built-in direct PTX fallback (slower than NVRTC); run 'warpspec install-nvrtc' for full GPU speed";

/// How `WARPSPEC_CUDA_BACKEND` asks CUDA kernels to be compiled
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Compiler {
    /// NVRTC, else the direct PTX fallback
    Nvrtc,
    Ptx,
    Oxide,
}

/// The cuda-oxide toolchain `WARPSPEC_CUDA_BACKEND=oxide` builds with
#[derive(Clone, Debug)]
pub struct Oxide {
    /// `CARGO_HOME` holding the pinned `cargo-oxide`, when `cargo xtask build install-oxide` put
    /// it in its own home; `None` uses the one on PATH
    pub cargo_home: Option<PathBuf>,
    /// The toolchain's own `llc`, so a stray one on PATH cannot change codegen
    pub llc: PathBuf,
    pub cuda_home: PathBuf,
}

impl GpuToolchain {
    /// The cuda-oxide toolchain, for a check that builds the per-spec GPU runner
    pub fn oxide(&self) -> Option<&Oxide> {
        match &self.build {
            CudaBuild::Oxide(o) => Some(o),
            CudaBuild::Nvrtc(_) | CudaBuild::Ptx(_) => None,
        }
    }
}

/// The setup step that installs the pinned cargo-oxide and its toolchain
fn install_oxide() -> String {
    format!(
        "run `cargo xtask build install-oxide` from a warpspec checkout, which installs Rust {OXIDE_TOOLCHAIN} with rust-src, rustc-dev and llvm-tools and cargo-oxide at {OXIDE_REPO}@{}",
        &OXIDE_REV[..12]
    )
}

/// A missing piece of the GPU setup, and how to supply it
fn missing(reason: impl Into<String>, hint: impl Into<String>) -> Blocker {
    Blocker::new(Kind::Device, reason, hint)
}

/// What finding the GPU toolchain may use beyond what is installed: the cache warpspec keeps
/// its own NVRTC in, and whether it may download one there
#[derive(Clone, Copy, Debug)]
pub struct GpuSetup<'a> {
    pub cache_root: &'a Path,
    /// Consent to download NVRTC when none is found (`nvrtc_install::consent`)
    pub nvrtc: Consent,
    /// Progress lines on stderr
    pub progress: bool,
    /// A `--simulate` check, which cuda-oxide's runner has no kernels for
    pub simulate: bool,
}

impl Backend {
    /// Resolves `choice`: the backend, or for a GPU this machine cannot use, which GPU backend
    /// this build has and what is missing for it. A build with the Metal backend (macOS) uses
    /// Metal as its GPU
    pub fn resolve(choice: BackendChoice, setup: GpuSetup) -> Result<Self, (Gpu, Blocker)> {
        if choice == BackendChoice::Cpu {
            return Ok(Self::Cpu);
        }
        #[cfg(all(feature = "metal", target_os = "macos"))]
        {
            // Metal compiles models itself, with no NVRTC to find or install
            let _ = setup;
            return crate::metal::detect()
                .map(Self::Metal)
                .map_err(|b| (Gpu::Metal, b));
        }
        #[allow(unreachable_code)]
        detect_gpu(setup).map(Self::Gpu).map_err(|b| (Gpu::Cuda, b))
    }

    /// The GPU backend this is, if any
    pub fn gpu(&self) -> Option<Gpu> {
        match self {
            Self::Cpu => None,
            Self::Gpu(_) => Some(Gpu::Cuda),
            #[cfg(all(feature = "metal", target_os = "macos"))]
            Self::Metal(_) => Some(Gpu::Metal),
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

/// `WARPSPEC_NO_GPU` set, which keeps every GPU backend off
pub fn no_gpu_env() -> Option<Blocker> {
    // WARPSPEC_NO_GPU forces the CPU, for tests and for machines whose GPU is busy
    std::env::var_os("WARPSPEC_NO_GPU")
        .is_some_and(|v| !v.is_empty())
        .then(|| {
            missing(
                "WARPSPEC_NO_GPU is set",
                "unset WARPSPEC_NO_GPU (it keeps every check off the GPU)",
            )
            .about(SubjectKind::Env, "WARPSPEC_NO_GPU")
        })
}

/// The compiler `WARPSPEC_CUDA_BACKEND` (`var`) picks, or why the CUDA backend it picks
/// cannot run the check. A simulation is refused cuda-oxide and direct PTX, which write no
/// simulation kernels, before any toolchain is looked for, as installing one would not help
fn compiler_choice(var: Option<&str>, simulate: bool) -> Result<Compiler, Blocker> {
    let compiler = match var {
        None | Some("" | "nvrtc") => Compiler::Nvrtc,
        Some("ptx") => Compiler::Ptx,
        Some("oxide") => Compiler::Oxide,
        Some(other) => {
            return Err(missing(
                format!("WARPSPEC_CUDA_BACKEND={other} is none of nvrtc, ptx and oxide"),
                "unset WARPSPEC_CUDA_BACKEND to compile with NVRTC, set it to ptx to write the kernels as PTX without NVRTC, or to oxide to build with cuda-oxide",
            )
            .about(SubjectKind::Env, "WARPSPEC_CUDA_BACKEND"));
        }
    };
    match compiler {
        Compiler::Oxide if simulate => return Err(crate::gpu_sim::oxide_blocker()),
        Compiler::Ptx if simulate => return Err(crate::gpu_sim::ptx_blocker()),
        // cuda-oxide and its toolchain layout are built and tested on Linux only
        Compiler::Oxide if cfg!(windows) => {
            return Err(missing(
                "cuda-oxide builds run on Linux only",
                "unset WARPSPEC_CUDA_BACKEND to compile the model with NVRTC, which Windows has",
            )
            .about(SubjectKind::Env, "WARPSPEC_CUDA_BACKEND"));
        }
        _ => {}
    }
    Ok(compiler)
}

/// The GPU toolchain, or what is missing from it; NVRTC, when no install has one, downloaded
/// into the cache with `setup`'s consent
pub fn detect_gpu(setup: GpuSetup) -> Result<GpuToolchain, Blocker> {
    if let Some(b) = no_gpu_env() {
        return Err(b);
    }
    let compiler = compiler_choice(
        std::env::var("WARPSPEC_CUDA_BACKEND").ok().as_deref(),
        setup.simulate,
    )?;

    // WARPSPEC_ARCH builds for that arch without probing a GPU, so a machine without one can
    // compile a model's kernels (`--build-only`) ahead of the run on the GPU machine
    let pinned_arch = std::env::var("WARPSPEC_ARCH").is_ok_and(|v| !v.is_empty());
    let (device, arch) = match std::env::var("WARPSPEC_ARCH")
        .ok()
        .filter(|v| !v.is_empty())
    {
        Some(arch) => {
            if !(arch.starts_with("sm_")
                && arch.len() > 3
                && arch[3..].chars().all(|c| c.is_ascii_digit()))
            {
                return Err(missing(
                    format!("WARPSPEC_ARCH={arch} is not a PTX target such as sm_120"),
                    "set WARPSPEC_ARCH to the GPU's compute capability as sm_XY, such as sm_120, or unset it to probe the GPU",
                )
                .about(SubjectKind::Env, "WARPSPEC_ARCH"));
            }
            ("GPU not probed (WARPSPEC_ARCH)".to_string(), arch)
        }
        None => probe_gpu()?,
    };

    let build = match compiler {
        Compiler::Oxide => CudaBuild::Oxide(detect_oxide()?),
        Compiler::Ptx => CudaBuild::Ptx(DirectPtx::Chosen),
        Compiler::Nvrtc => {
            let found = crate::nvrtc_install::find_or_install(
                setup.cache_root,
                &arch,
                setup.nvrtc,
                setup.progress,
            );
            if let Ok(found) = &found
                && let Some(dir) = &found.installed
                && setup.progress
            {
                eprintln!(
                    "warpspec: installed NVRTC {}.{} into {}",
                    found.nvrtc.version.0,
                    found.nvrtc.version.1,
                    dir.display()
                );
            }
            // the driver is only worth loading once NVRTC is missing
            nvrtc_or_ptx(found.map(|f| f.nvrtc), setup.simulate, || {
                pinned_arch || warpspec_cuda::driver::Driver::load().is_ok()
            })?
        }
    };
    Ok(GpuToolchain {
        device,
        arch,
        build,
    })
}

/// NVRTC when one was found, else the direct PTX fallback when `can_load` says the driver can
/// load its PTX (or a pinned arch builds ahead of the run); a `WARPSPEC_NVRTC` that does not
/// load stays an error, since it names the NVRTC the user wants, and so does a missing NVRTC
/// for a simulation, whose kernels only NVRTC compiles
fn nvrtc_or_ptx(
    found: Result<Nvrtc, Blocker>,
    simulate: bool,
    can_load: impl FnOnce() -> bool,
) -> Result<CudaBuild, Blocker> {
    match found {
        Ok(n) => Ok(CudaBuild::Nvrtc(Arc::new(n))),
        Err(b)
            if b.subject
                .as_ref()
                .is_some_and(|s| s.kind == SubjectKind::Env && s.name == "WARPSPEC_NVRTC") =>
        {
            Err(b)
        }
        Err(b) if !simulate && can_load() => Ok(CudaBuild::Ptx(DirectPtx::Fallback(b))),
        Err(b) => Err(b),
    }
}

/// The pinned cuda-oxide toolchain, or what is missing from it
fn detect_oxide() -> Result<Oxide, Blocker> {
    let cargo_home = oxide_home();
    let on_path = which("cargo-oxide");
    if cargo_home.is_none() && on_path.is_none() {
        return Err(missing("cargo-oxide is not installed", install_oxide()));
    }

    // the probes run as process groups too, so a killed warpspec takes them with it
    let sysroot = crate::proc::output(
        Command::new("rustc")
            .arg(format!("+{OXIDE_TOOLCHAIN}"))
            .args(["--print", "sysroot"])
            .env_remove("RUSTUP_TOOLCHAIN"),
    )
    .ok()
    .filter(|o| o.status.success())
    .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
    .ok_or_else(|| {
        missing(
            format!("Rust {OXIDE_TOOLCHAIN} is not installed"),
            install_oxide(),
        )
    })?;
    let host = crate::proc::output(
        Command::new("rustc")
            .arg(format!("+{OXIDE_TOOLCHAIN}"))
            .arg("-vV")
            .env_remove("RUSTUP_TOOLCHAIN"),
    )
    .ok()
    .and_then(|o| {
        String::from_utf8_lossy(&o.stdout)
            .lines()
            .find_map(|l| l.strip_prefix("host: ").map(str::to_string))
    })
    .ok_or_else(|| {
        missing(
            format!("rustc +{OXIDE_TOOLCHAIN} reports no host triple"),
            format!("reinstall the toolchain: rustup toolchain install {OXIDE_TOOLCHAIN}"),
        )
    })?;
    let llc = sysroot.join("lib/rustlib").join(host).join("bin/llc");
    if !llc.is_file() {
        return Err(missing(
            format!("no llc for Rust {OXIDE_TOOLCHAIN}"),
            format!("rustup component add llvm-tools --toolchain {OXIDE_TOOLCHAIN}"),
        ));
    }

    let cuda_home = std::env::var_os("CUDA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/local/cuda"));
    if !cuda_home.join("nvvm/libdevice/libdevice.10.bc").is_file() {
        return Err(missing(
            format!("no CUDA toolkit at {}", cuda_home.display()),
            "install the CUDA toolkit, or set CUDA_HOME to the one installed",
        )
        .about(SubjectKind::Env, "CUDA_HOME"));
    }

    Ok(Oxide {
        cargo_home,
        llc,
        cuda_home,
    })
}

/// The GPU's PTX target, such as `sm_120`, from WARPSPEC_ARCH or nvidia-smi, when either
/// names one
pub fn gpu_arch() -> Option<String> {
    std::env::var("WARPSPEC_ARCH")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| probe_gpu().ok().map(|(_, arch)| arch))
}

/// The GPU's name and PTX target, from nvidia-smi
fn probe_gpu() -> Result<(String, String), Blocker> {
    let no_driver = || {
        missing(
            "no NVIDIA GPU found (nvidia-smi cannot reach a driver)",
            "load the NVIDIA kernel driver; `nvidia-smi` should list the GPU",
        )
    };
    // nvidia-smi took longer to fail on a machine without the driver than a small check
    // takes, and needs the kernel driver, which Linux shows under /proc and /dev, or WSL's
    // GPU device
    if cfg!(target_os = "linux") && driver_absent(Path::new("/")) && which("nvidia-smi").is_some() {
        return Err(no_driver());
    }
    let smi = crate::proc::output(
        Command::new("nvidia-smi").args(["--query-gpu=name,compute_cap", "--format=csv,noheader"]),
    );
    match smi {
        Ok(o) if o.status.success() => gpu_target(&String::from_utf8_lossy(&o.stdout)),
        Ok(_) => Err(no_driver()),
        Err(_) => Err(missing(
            "no NVIDIA GPU found (nvidia-smi is not installed)",
            "install the NVIDIA driver, which provides nvidia-smi",
        )),
    }
}

/// Whether the system under `root` surely has no NVIDIA driver nvidia-smi could reach: none
/// of the kernel module's /proc entry, its control and first GPU devices, which a container
/// may be given without that /proc entry, or WSL's GPU device, through which WSL's nvidia-smi
/// reaches the Windows driver. A path that cannot be checked, as a restricted /proc leaves
/// it, might be there, so nvidia-smi decides
fn driver_absent(root: &Path) -> bool {
    [
        "proc/driver/nvidia",
        "dev/nvidiactl",
        "dev/nvidia0",
        "dev/dxg",
    ]
    .iter()
    .all(|p| matches!(root.join(p).try_exists(), Ok(false)))
}

/// The device and PTX target from nvidia-smi's `name, compute_cap` rows. The runner uses
/// CUDA device 0, whose nvidia-smi row depends on CUDA_VISIBLE_DEVICES and
/// CUDA_DEVICE_ORDER, so GPUs of different architectures need WARPSPEC_ARCH
fn gpu_target(rows: &str) -> Result<(String, String), Blocker> {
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
                .ok_or_else(|| {
                    missing(
                        format!("unexpected nvidia-smi output {l:?}"),
                        "set WARPSPEC_ARCH to the GPU's compute capability as sm_XY, such as sm_120, to skip the probe",
                    )
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let Some((device, arch)) = gpus.first().cloned() else {
        return Err(missing(
            "no NVIDIA GPU found (nvidia-smi lists none)",
            "check that CUDA_VISIBLE_DEVICES leaves a GPU visible and `nvidia-smi` lists it",
        ));
    };
    if let Some((_, other)) = gpus.iter().find(|(_, a)| *a != arch) {
        return Err(missing(
            format!("GPUs of different architectures ({arch}, {other})"),
            "set WARPSPEC_ARCH to the architecture of CUDA device 0, such as sm_120",
        )
        .about(SubjectKind::Env, "WARPSPEC_ARCH"));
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
    fn a_driver_shows_in_proc_or_dev_or_as_wsl_s_gpu_device() {
        let root = tempfile::tempdir().unwrap();
        assert!(driver_absent(root.path()));
        for marker in [
            "proc/driver/nvidia",
            "dev/nvidiactl",
            "dev/nvidia0",
            "dev/dxg",
        ] {
            let root = tempfile::tempdir().unwrap();
            let path = root.path().join(marker);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, "").unwrap();
            assert!(!driver_absent(root.path()), "{marker}");
        }
    }

    /// A /proc the check cannot look into might hold the driver
    #[cfg(unix)]
    #[test]
    fn an_unreadable_proc_is_not_taken_as_no_driver() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let proc = root.path().join("proc");
        std::fs::create_dir_all(proc.join("driver")).unwrap();
        std::fs::set_permissions(&proc, std::fs::Permissions::from_mode(0o000)).unwrap();
        // root reads it anyway, so the case exists only for other users
        let blocked = std::fs::read_dir(&proc).is_err();
        let absent = driver_absent(root.path());
        std::fs::set_permissions(&proc, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(absent, !blocked);
    }

    #[test]
    fn gpu_target_needs_one_architecture() {
        assert_eq!(
            gpu_target("NVIDIA GeForce RTX 5090, 12.0\nNVIDIA GeForce RTX 5090, 12.0\n"),
            Ok(("NVIDIA GeForce RTX 5090".to_string(), "sm_120".to_string()))
        );
        let mixed = gpu_target("NVIDIA GeForce RTX 5090, 12.0\nNVIDIA A100-SXM4-80GB, 8.0\n")
            .expect_err("mixed architectures are ambiguous");
        assert!(mixed.reason.contains("sm_120, sm_80"), "{mixed}");
        assert!(mixed.hint.contains("WARPSPEC_ARCH"), "{mixed}");
        assert!(gpu_target("").is_err());
    }

    /// Without NVRTC the check falls back on direct PTX only where the driver can load it,
    /// keeping why NVRTC is missing; a broken WARPSPEC_NVRTC is never covered up
    #[test]
    fn missing_nvrtc_falls_back_on_direct_ptx_where_the_driver_loads() {
        let absent = || missing("no NVRTC found", "run `warpspec install-nvrtc`");
        match nvrtc_or_ptx(Err(absent()), false, || true) {
            Ok(CudaBuild::Ptx(DirectPtx::Fallback(b))) => {
                assert_eq!(b.reason, "no NVRTC found")
            }
            other => panic!("{other:?}"),
        }
        let b = nvrtc_or_ptx(Err(absent()), false, || false).expect_err("no driver");
        assert_eq!(b.reason, "no NVRTC found");
        let broken = missing(
            "WARPSPEC_NVRTC=/x does not load",
            "fix or unset WARPSPEC_NVRTC",
        )
        .about(SubjectKind::Env, "WARPSPEC_NVRTC");
        let b = nvrtc_or_ptx(Err(broken), false, || panic!("the driver is not consulted"))
            .expect_err("an override that does not load");
        assert_eq!(b.subject.expect("a subject").name, "WARPSPEC_NVRTC");
        // a simulation's kernels only NVRTC compiles, so its absence stays the reason
        let b = nvrtc_or_ptx(Err(absent()), true, || {
            panic!("the driver is not consulted")
        })
        .expect_err("a simulation without NVRTC");
        assert_eq!(b.reason, "no NVRTC found");
    }

    /// A simulation under WARPSPEC_CUDA_BACKEND=oxide or ptx is a mode blocker that points at
    /// NVRTC, found before any cuda-oxide toolchain is looked for, so it never asks for an
    /// install that could not run it
    #[test]
    fn oxide_and_ptx_refuse_a_simulation_before_any_toolchain() {
        let b = compiler_choice(Some("oxide"), true).expect_err("cuda-oxide has no simulation");
        assert_eq!(b.kind, Kind::Mode, "{b}");
        assert_eq!(
            b.subject.as_ref().map(|s| s.name.as_str()),
            Some("WARPSPEC_CUDA_BACKEND")
        );
        assert!(b.hint.contains("NVRTC"), "{b}");
        assert!(!b.hint.contains("cargo-oxide"), "{b}");
        let b = compiler_choice(Some("ptx"), true).expect_err("direct PTX has no simulation");
        assert_eq!(b.kind, Kind::Mode, "{b}");
        assert_eq!(
            b.subject.as_ref().map(|s| s.name.as_str()),
            Some("WARPSPEC_CUDA_BACKEND")
        );
        assert!(b.hint.contains("NVRTC"), "{b}");
        assert_eq!(compiler_choice(None, true), Ok(Compiler::Nvrtc));
        assert_eq!(compiler_choice(Some("nvrtc"), true), Ok(Compiler::Nvrtc));
        assert_eq!(compiler_choice(Some("ptx"), false), Ok(Compiler::Ptx));
        if !cfg!(windows) {
            assert_eq!(compiler_choice(Some("oxide"), false), Ok(Compiler::Oxide));
        }
        let bad = compiler_choice(Some("clang"), true).expect_err("none of nvrtc, ptx and oxide");
        assert_eq!(bad.kind, Kind::Device, "{bad}");
    }
}

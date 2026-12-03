//! Checks a GPU backend cannot run, whatever found why: the machine (no device or toolchain),
//! the flags (a mode the backend lacks, such as `--simulate` on cuda-oxide), the generator (liveness PROPERTIES, what the lowering
//! refused) or the kernel compiler. Each reason is a warpspec-lir `gpu::Blocker`, naming the
//! TLA+ variable, property or flag it concerns, where the spec declares it, and how to make
//! the model GPU-eligible. Under the auto choice the check goes on on the CPU with a note;
//! `--gpu` stops with the blockers' hints and `or rerun with --cpu`. Either way the report's
//! `gpu_ineligible` holds the blockers

use std::path::Path;

use serde::Serialize;
use warpspec_lir::gpu::{Blocker, Kind, SubjectKind};

use crate::backend::{Backend, BackendChoice, CudaBuild};
use crate::check::CheckOptions;
use crate::outcome::{Stop, StopKind};
use crate::report::Draft;

/// A GPU backend
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Gpu {
    /// Apple silicon through Metal
    Metal,
    /// NVIDIA GPUs through CUDA
    Cuda,
}

impl Gpu {
    /// The GPU backend this build of warpspec has: Metal on macOS, CUDA elsewhere
    pub fn of_build() -> Self {
        if cfg!(all(feature = "metal", target_os = "macos")) {
            Gpu::Metal
        } else {
            Gpu::Cuda
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Gpu::Metal => "Metal",
            Gpu::Cuda => "CUDA",
        }
    }
}

/// Why a check did not run on its GPU backend, as the JSON report's `gpu_ineligible` gives it
#[derive(Clone, Debug, Serialize)]
pub struct Ineligible {
    pub backend: Gpu,
    pub outcome: Outcome,
    pub blockers: Vec<Blocker>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The check went on on the CPU
    CpuFallback,
    /// The check stopped
    Refused,
}

/// Records why `gpu` cannot run the check: under the auto choice the check goes on on the CPU
/// with a note saying why; under `--gpu` it stops
pub fn off_gpu(
    opts: &CheckOptions,
    report: &mut Draft,
    gpu: Gpu,
    blockers: Vec<Blocker>,
) -> Result<(), Stop> {
    fall_back(opts, report, gpu, blockers, true)
}

/// [`off_gpu`] for a machine with no GPU for `gpu` at all, as most CPU-only machines are:
/// under the auto choice the report and `--json` keep why, but stderr stays quiet, as the
/// probe finding nothing is no news on every check such a machine runs
pub fn no_gpu(
    opts: &CheckOptions,
    report: &mut Draft,
    gpu: Gpu,
    blocker: Blocker,
) -> Result<(), Stop> {
    fall_back(opts, report, gpu, vec![blocker], false)
}

fn fall_back(
    opts: &CheckOptions,
    report: &mut Draft,
    gpu: Gpu,
    blockers: Vec<Blocker>,
    loud: bool,
) -> Result<(), Stop> {
    if opts.backend == BackendChoice::Gpu {
        return Err(refuse(opts, report, gpu, blockers));
    }
    // a machine whose GPU setup is incomplete sees this on every check, so it says how to
    // skip the probe
    let lead = if blockers.iter().all(|b| b.kind == Kind::Device) {
        "checking on the CPU (--cpu skips this probe)"
    } else {
        "checking on the CPU"
    };
    if loud {
        print(opts, &format!("note: {lead}"), gpu, &blockers);
    }
    report
        .notes
        .push(format!("{lead}: {}", summary(gpu, &blockers)));
    report.gpu_ineligible = Some(Ineligible {
        backend: gpu,
        outcome: Outcome::CpuFallback,
        blockers,
    });
    Ok(())
}

/// `backend`, or the CPU when a flag asks a GPU backend for what it does not support yet;
/// `--gpu` refuses the flag instead. A simulation walks on the lowered kernels, which take
/// `--no-deadlock` at run time; cuda-oxide, which has none, is refused it when the backend
/// is resolved (`backend::detect_gpu`)
pub fn unless_unsupported(
    opts: &CheckOptions,
    report: &mut Draft,
    backend: Backend,
) -> Result<Backend, Stop> {
    if opts.simulate.is_some() {
        return Ok(backend);
    }
    Ok(match lowered(&backend) {
        Some(gpu) if leaves_gpu(opts, report, gpu)? => Backend::Cpu,
        _ => backend,
    })
}

/// The GPU backend `backend` searches with kernels lowered from the model, which bake in the
/// cfg's CHECK_DEADLOCK: Metal, or CUDA through NVRTC or the direct PTX emitter. The per-spec
/// runners, cuda-oxide's among them, read `--no-deadlock` at run time
pub fn lowered(backend: &Backend) -> Option<Gpu> {
    match backend {
        #[cfg(all(feature = "metal", target_os = "macos"))]
        Backend::Metal(_) => Some(Gpu::Metal),
        Backend::Gpu(tc) if matches!(tc.build, CudaBuild::Nvrtc(_) | CudaBuild::Ptx(_)) => {
            Some(Gpu::Cuda)
        }
        _ => None,
    }
}

/// Whether a check on `gpu`'s lowered kernels goes to the CPU, as a flag asks for what they
/// do not support yet; `--gpu` refuses the flag instead
pub fn leaves_gpu(opts: &CheckOptions, report: &mut Draft, gpu: Gpu) -> Result<bool, Stop> {
    if !opts.no_deadlock {
        return Ok(false);
    }
    let b = Blocker::new(
        Kind::Mode,
        format!(
            "the {} backend does not support --no-deadlock yet",
            gpu.name()
        ),
        format!(
            "drop --no-deadlock, or set CHECK_DEADLOCK FALSE in the cfg, which {} honours",
            gpu.name()
        ),
    )
    .about(SubjectKind::Flag, "--no-deadlock");
    off_gpu(opts, report, gpu, vec![b])?;
    Ok(true)
}

/// The stop under `--gpu` for what keeps `gpu` from the check
pub fn refuse(opts: &CheckOptions, report: &mut Draft, gpu: Gpu, blockers: Vec<Blocker>) -> Stop {
    // the stop names a lone blocker with its place and every hint, so only several blockers,
    // whose places the stop's one line leaves out, are listed first
    if opts.progress && blockers.len() > 1 {
        for line in lines(gpu, &blockers, &[]) {
            eprintln!("warpspec: {}", line.replace("{lead}", "error: --gpu"));
        }
    }
    let message = format!("--gpu: {}", summary(gpu, &blockers));
    // --frontier sizes the GPU's frontier alone, so clap refuses it beside --cpu
    let cpu = if opts.frontier.is_some() {
        "rerun with --cpu in place of --gpu and without --frontier"
    } else {
        "rerun with --cpu"
    };
    let hint = format!("{}, or {cpu}", hints(&blockers).join("; "));
    let kind = stop_kind(&blockers[0]);
    report.gpu_ineligible = Some(Ineligible {
        backend: gpu,
        outcome: Outcome::Refused,
        blockers,
    });
    Stop::new(kind, message).with_hint(hint)
}

/// The blockers on stderr, after `lead`, when the check shows progress
fn print(opts: &CheckOptions, lead: &str, gpu: Gpu, blockers: &[Blocker]) {
    if opts.progress {
        for line in lines(gpu, blockers, &hints(blockers)) {
            eprintln!("warpspec: {}", line.replace("{lead}", lead));
        }
    }
}

/// The Stop a refusal is, by what blocks the GPU
fn stop_kind(b: &Blocker) -> StopKind {
    match b.kind {
        Kind::Device => StopKind::GpuUnavailable,
        Kind::Mode | Kind::Liveness | Kind::PrunedChecks => StopKind::Usage,
        Kind::KernelCompile => StopKind::Build,
        Kind::Capacity => StopKind::Capacity,
        Kind::WideInteger { .. }
        | Kind::UnsupportedConstruct
        | Kind::CpuOnlyBuiltin
        | Kind::InternedHandle => StopKind::Generation,
    }
}

/// One line for the report: a lone blocker with where it is, several by their reasons after
/// the backend's name (the JSON and the stderr list give each one's place)
fn summary(gpu: Gpu, blockers: &[Blocker]) -> String {
    match blockers {
        [b] => short(b),
        bs => format!(
            "the {} backend cannot check this model: {}",
            gpu.name(),
            bs.iter()
                .map(|b| b.reason.as_str())
                .collect::<Vec<_>>()
                .join("; ")
        ),
    }
}

/// The blocker's reason and its place in the spec, by file name: every place is in the spec
/// the check names
fn short(b: &Blocker) -> String {
    match &b.location {
        Some(l) => {
            let file = Path::new(&l.file)
                .file_name()
                .map_or_else(|| l.file.clone(), |f| f.to_string_lossy().into_owned());
            format!("{} ({file}:{}:{})", b.reason, l.line, l.column)
        }
        None => b.reason.clone(),
    }
}

/// The blockers' distinct hints, in order
fn hints(blockers: &[Blocker]) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for b in blockers {
        if !out.contains(&b.hint.as_str()) {
            out.push(&b.hint);
        }
    }
    out
}

/// The stderr lines, each after `warpspec: `, with `{lead}` for what happens to the check
fn lines(gpu: Gpu, blockers: &[Blocker], hints: &[&str]) -> Vec<String> {
    let mut out = match blockers {
        [b] => vec![format!("{{lead}}: {}", short(b))],
        bs => std::iter::once(format!(
            "{{lead}}: the {} backend cannot check this model:",
            gpu.name()
        ))
        .chain(bs.iter().map(|b| format!("  - {}", short(b))))
        .collect(),
    };
    out.extend(hints.iter().map(|h| format!("  to check on the GPU: {h}")));
    out
}

/// The blockers the generator wrote with `--gpu-eligibility`
pub fn read(path: &Path) -> Result<Vec<Blocker>, Stop> {
    #[derive(serde::Deserialize)]
    struct File {
        blockers: Vec<Blocker>,
    }
    let bad = |e: String| {
        Stop::new(
            StopKind::Generation,
            format!("the generator's GPU eligibility {}: {e}", path.display()),
        )
    };
    let text = std::fs::read_to_string(path).map_err(|e| bad(e.to_string()))?;
    let file: File = serde_json::from_str(&text).map_err(|e| bad(e.to_string()))?;
    Ok(file.blockers)
}

#[cfg(test)]
mod tests {
    use warpspec_lir::gpu::Location;

    use super::*;

    fn live(name: &str, line: u32) -> Blocker {
        Blocker::new(
            Kind::Liveness,
            format!("PROPERTY {name} needs the liveness pass"),
            "rerun with --skip-liveness",
        )
        .about(SubjectKind::Property, name)
        .at(Some(Location {
            file: "/specs/Spec.tla".into(),
            line,
            column: 1,
        }))
    }

    #[test]
    fn several_blockers_list_each_and_share_a_hint() {
        let bs = [live("A", 3), live("B", 4)];
        let hs = hints(&bs);
        assert_eq!(hs, ["rerun with --skip-liveness"]);
        assert_eq!(
            lines(Gpu::Metal, &bs, &hs),
            [
                "{lead}: the Metal backend cannot check this model:",
                "  - PROPERTY A needs the liveness pass (Spec.tla:3:1)",
                "  - PROPERTY B needs the liveness pass (Spec.tla:4:1)",
                "  to check on the GPU: rerun with --skip-liveness",
            ]
        );
        assert_eq!(
            summary(Gpu::Metal, &bs),
            "the Metal backend cannot check this model: PROPERTY A needs the liveness pass; \
             PROPERTY B needs the liveness pass"
        );
        assert_eq!(
            summary(Gpu::Cuda, &bs[..1]),
            "PROPERTY A needs the liveness pass (Spec.tla:3:1)"
        );
        assert_eq!(stop_kind(&bs[0]), StopKind::Usage);
    }
}

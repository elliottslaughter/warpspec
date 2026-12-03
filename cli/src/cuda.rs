//! The CUDA backend through NVRTC: the generator lowers the model to CUDA C++
//! (`--emit-cuda`), and warpspec-cuda compiles it in this process and searches it on the GPU,
//! so a check needs neither rustc nor cuda-oxide. Without NVRTC (or with
//! `WARPSPEC_CUDA_BACKEND=ptx`) warpspec-ptx writes the same kernels as PTX from the
//! generator's Rust model, and the driver compiles them. `WARPSPEC_CUDA_BACKEND=oxide` skips
//! this stage for the per-spec runner built with cuda-oxide
//!
//! The search reports through the runner's own formats (its JSON summary, and a
//! `checker error:` message on a stop), so `outcome::parse_runner` ranks its result exactly
//! as it ranks the runner's, and a violation goes to the CPU runner only for its trace

use std::path::Path;

use serde_json::json;
use warpspec_cuda::search::{Options, SearchError, Searched, SpillConfig};
use warpspec_cuda::{CompileError, Model, ModelMeta};
use warpspec_lir::gpu::{Blocker, Kind, SubjectKind};

use crate::backend::{Backend, CudaBuild, DirectPtx, GpuToolchain, PTX_FALLBACK_NOTE};
use crate::cache::Cache;
use crate::check::{CheckOptions, describe, note_to};
use crate::eligibility::{Gpu, off_gpu};
use crate::outcome::{
    EvalError, OverflowSite, RunnerOutcome, Stop, StopKind, Verdict, level_failures, parse_runner,
};
use crate::report::{CacheInfo, Draft};

/// The table a search uses when `--slots` leaves it out, as the runner's default
const DEFAULT_SLOTS: u64 = 1 << 27;
/// The frontier a search uses when `--frontier` leaves it out, as the runner's default
const DEFAULT_FRONTIER: u64 = 1 << 24;

/// What the NVRTC search leaves for the rest of a check
pub enum Stage {
    /// The final verdict
    Done(Verdict),
    /// Go on with this backend, the CPU after a search; with what the search found when it
    /// stopped on a violation whose counterexample trace the CPU runner reconstructs
    Then(Backend, Option<Found>),
}

/// The failure the search stopped on, which the CPU runner traces
pub struct Found {
    /// The search's verdict
    pub verdict: Verdict,
    /// Every failure the search's last level raised (`outcome::level_failures`), its verdict
    /// among them: the CPU, in TLC's order, may meet another of them first
    pub level: Vec<Verdict>,
}

impl Found {
    /// The check's verdict once the CPU runner, rerun for the trace, reported `cpu`, with the
    /// notes that say where the verdict and its trace came from. Both searches are exact, so
    /// the CPU stops on the GPU's failure or, when the GPU's last level failed more than one
    /// way, on whichever of them TLC's order meets first; anything else is a disagreement
    pub fn settle(self, cpu: &RunnerOutcome) -> Result<(Verdict, Vec<String>), Stop> {
        let gpu = Gpu::Cuda.name();
        // the trace is extra: a rerun that stopped before a verdict of the model, out of memory
        // or on a limit of its own, leaves the GPU's verdict standing
        if let Verdict::Stopped(stop) = &cpu.verdict {
            return Ok((
                self.verdict,
                vec![format!(
                    "the {gpu} search found the violation; no counterexample trace: the CPU runner, rerun for it, stopped first: {}",
                    stop.message
                )],
            ));
        }
        let same = |v: &Verdict| same_failure(v, &cpu.verdict);
        let (verdict, found) = if same(&self.verdict) {
            // the CPU's, which names the action of an overflow in Next
            (
                cpu.verdict.clone(),
                format!("the {gpu} search found the violation"),
            )
        } else if self.level.iter().any(same) {
            (
                cpu.verdict.clone(),
                format!(
                    "the {gpu} search's last level failed more than one way; the CPU runner, in TLC's order, met this failure first"
                ),
            )
        } else {
            return Err(Stop::new(
                StopKind::Runner,
                format!(
                    "the {gpu} and CPU searches disagree: {gpu} found {:?}, the CPU {:?}",
                    self.verdict, cpu.verdict
                ),
            ));
        };
        let mut notes = Vec::new();
        if cpu.trace.is_some() || cpu.lasso_trace.is_some() {
            notes.push(format!("{found}; the CPU runner reconstructed its trace"));
        } else {
            // the runner's own reason, such as a --trace-limit too low, which the check's
            // runner log (the GPU search's) would otherwise lose
            notes.push(format!(
                "{found}; the CPU runner, rerun for its trace, made none"
            ));
            notes.extend(
                cpu.log
                    .iter()
                    .filter(|l| l.starts_with("no counterexample trace:"))
                    .cloned(),
            );
        }
        Ok((verdict, notes))
    }
}

/// Whether the CPU runner's verdict `cpu` is the failure `gpu` the search reported: the same,
/// but for the action of an overflow in Next, which only the CPU runner's trace names
fn same_failure(gpu: &Verdict, cpu: &Verdict) -> bool {
    let next = |v: &Verdict| {
        matches!(
            v,
            Verdict::Error(EvalError::EncodingOverflow(OverflowSite::Next { .. }))
        )
    };
    (next(gpu) && next(cpu)) || format!("{gpu:?}") == format!("{cpu:?}")
}

/// The lowered model the generator wrote to `cu`, with its metadata beside it as .json; the
/// generator writes them only for a model its GPU eligibility leaves on CUDA
fn load(cu: &Path) -> Result<Model, Stop> {
    let read = |p: &Path| {
        std::fs::read_to_string(p).map_err(|e| {
            Stop::new(
                StopKind::Generation,
                format!("read the CUDA C++ model {}: {e}", p.display()),
            )
        })
    };
    // through `parse`, which reads an older generator's metadata too
    let meta = serde_json::from_str(&read(&cu.with_extension("json"))?)
        .and_then(ModelMeta::parse)
        .map_err(|e| {
            Stop::new(
                StopKind::Generation,
                format!("the CUDA C++ model's metadata: {e}"),
            )
        })?;
    Ok(Model {
        meta,
        cu: read(cu)?,
    })
}

/// Goes on with the CPU after a blocker the auto choice falls back on
fn to_cpu(opts: &CheckOptions, report: &mut Draft, blockers: Vec<Blocker>) -> Result<Stage, Stop> {
    off_gpu(opts, report, Gpu::Cuda, blockers)?;
    describe(report, opts, &Backend::Cpu);
    Ok(Stage::Then(Backend::Cpu, None))
}

/// Runs the CUDA search of a check on `backend`, from the generator's lowering at `cu` and,
/// for the direct PTX emitter, its Rust model at `rs`, which the check's GPU eligibility
/// already cleared. Kernels the compiler refuses, a machine whose driver or device the search
/// cannot use, and tables too large for the GPU go to the CPU under the auto choice; `--gpu`
/// refuses them
pub fn stage(
    opts: &CheckOptions,
    cu: &Path,
    rs: &Path,
    report: &mut Draft,
    backend: Backend,
    cache: &Cache,
) -> Result<Stage, Stop> {
    let tc = match &backend {
        Backend::Gpu(tc) => match &tc.build {
            CudaBuild::Nvrtc(_) | CudaBuild::Ptx(_) => tc.clone(),
            CudaBuild::Oxide(_) => return Ok(Stage::Then(backend, None)),
        },
        _ => return Ok(Stage::Then(backend, None)),
    };
    let model = load(cu)?;
    // the hook for GPU liveness: a model whose PROPERTIES need the liveness pass never gets
    // here (the generator's eligibility sends it to the CPU), so a GPU liveness pass would
    // lift that blocker for CUDA and run after the safety search below
    debug_assert!(!model.meta.live() || opts.generator.skip_liveness);

    let (kernels, cache_dir, library) = match &tc.build {
        CudaBuild::Nvrtc(nvrtc) => match compile_nvrtc(opts, &tc, nvrtc, &model, cache)? {
            Ok((k, dir)) => (
                k,
                dir,
                format!(" ({}, {})", nvrtc.path, nvrtc.source.name()),
            ),
            Err(b) => return to_cpu(opts, report, vec![b]),
        },
        CudaBuild::Ptx(why) => match compile_ptx(opts, &tc, rs, &model, cache)? {
            Ok((k, dir)) => {
                if let DirectPtx::Fallback(missing) = why {
                    note_to(report, opts, PTX_FALLBACK_NOTE.to_string());
                    // why NVRTC is missing, such as a download `--install-nvrtc` asked for
                    // that failed, is what to fix for full speed
                    note_to(report, opts, format!("no NVRTC: {}", missing.reason));
                }
                (k, dir, String::new())
            }
            // NVRTC would compile what the fallback refuses, so its absence is a reason too
            Err(b) => return to_cpu(opts, report, with_missing_nvrtc(&tc.build, b)),
        },
        CudaBuild::Oxide(_) => unreachable!("cuda-oxide builds return above"),
    };
    report.cache = Some(CacheInfo {
        key: kernels.key().to_string(),
        // a check with a lowering always runs the generator, which writes it
        inputs_hit: false,
        hit: kernels.cached(),
        dir: cache_dir.clone(),
    });
    report.timings.build_s = kernels.compile_s();
    if opts.build_only {
        note_to(
            report,
            opts,
            format!(
                "compiled the model's kernels for {} with {}{library}{}",
                tc.arch,
                kernels.compiler(),
                match &cache_dir {
                    Some(d) => format!(", cached in {}", d.display()),
                    None => String::new(),
                }
            ),
        );
        return Ok(Stage::Done(Verdict::Built));
    }
    search(opts, report, &tc, &model, &kernels)
}

/// The blockers for `b` under `build`: `b`, after the missing NVRTC when the kernels are the
/// fallback's
fn with_missing_nvrtc(build: &CudaBuild, b: Blocker) -> Vec<Blocker> {
    match build {
        CudaBuild::Ptx(DirectPtx::Fallback(missing)) => vec![missing.clone(), b],
        _ => vec![b],
    }
}

/// The stack the direct PTX emitter runs on
const PTX_STACK: usize = 256 << 20;

/// The model's kernels written as PTX by warpspec-ptx from the generator's Rust model at
/// `rs`, cached under `ptx/`, apart from NVRTC's; or the blocker that sends the check to the
/// CPU
fn compile_ptx(
    opts: &CheckOptions,
    tc: &GpuToolchain,
    rs: &Path,
    model: &Model,
    cache: &Cache,
) -> Result<Result<(warpspec_cuda::Kernels, Option<std::path::PathBuf>), Blocker>, Stop> {
    let cache_dir = (!opts.no_cache).then(|| cache.root.join("ptx"));
    if opts.progress {
        eprintln!(
            "warpspec: writing the model's kernels for {} as PTX (no NVRTC)",
            tc.arch
        );
    }
    let src = std::fs::read_to_string(rs).map_err(|e| {
        Stop::new(
            StopKind::Generation,
            format!("read the generated model {}: {e}", rs.display()),
        )
    })?;
    // lowering and emitting recurse as deeply as the model's expressions nest, which a large
    // model takes past a main thread's stack (1 MiB on Windows)
    let compiled = std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(PTX_STACK)
            .spawn_scoped(s, || {
                let lir = warpspec_lir::lower(&src).map_err(CompileError::Direct)?;
                warpspec_cuda::compile_direct(model, &lir, &tc.arch, cache_dir.as_deref())
            })
            .map(|h| h.join())
    });
    match compiled {
        Ok(Ok(Ok(k))) => Ok(Ok((k, cache_dir))),
        Ok(Ok(Err(CompileError::Direct(b)))) => Ok(Err(b)),
        Ok(Ok(Err(e))) => Err(Stop::new(StopKind::Build, e.to_string())),
        Ok(Err(_)) => Err(Stop::new(
            StopKind::Build,
            "the direct PTX emitter panicked",
        )),
        Err(e) => Err(Stop::new(
            StopKind::Build,
            format!("start the direct PTX emitter's thread: {e}"),
        )),
    }
}

/// The model's kernels compiled by `nvrtc`, cached under `cuda/`; or the blocker that sends
/// the check to the CPU
fn compile_nvrtc(
    opts: &CheckOptions,
    tc: &GpuToolchain,
    nvrtc: &warpspec_cuda::nvrtc::Nvrtc,
    model: &Model,
    cache: &Cache,
) -> Result<Result<(warpspec_cuda::Kernels, Option<std::path::PathBuf>), Blocker>, Stop> {
    let cache_dir = (!opts.no_cache).then(|| cache.root.join("cuda"));
    if opts.progress {
        eprintln!("warpspec: compiling the model for {} with NVRTC", tc.arch);
    }
    let library = format!("{}, {}", nvrtc.path, nvrtc.source.name());
    let kernels = match warpspec_cuda::compile(nvrtc, model, &tc.arch, cache_dir.as_deref()) {
        Ok(k) => k,
        Err(e @ CompileError::UnsupportedArch { .. }) => {
            // the download is worth naming only when a pinned release compiles for the GPU
            let download = crate::nvrtc_install::capability(&tc.arch)
                .is_some_and(crate::nvrtc_install::offers)
                && std::env::var_os("WARPSPEC_NVRTC").is_none_or(|v| v.is_empty());
            let b = Blocker::new(
                Kind::Device,
                format!("{e} ({library})"),
                format!(
                    "set WARPSPEC_ARCH to a target this NVRTC supports if the GPU is not {}, {}or install a CUDA toolkit whose NVRTC supports it and point CUDA_HOME or WARPSPEC_NVRTC at it",
                    tc.arch,
                    if download {
                        "pass --install-nvrtc (or run `warpspec install-nvrtc`) to download an NVRTC that does, "
                    } else {
                        ""
                    }
                ),
            )
            .about(SubjectKind::Env, "WARPSPEC_ARCH");
            return Ok(Err(b));
        }
        Err(CompileError::Compile { log }) => {
            let b = Blocker::new(
                Kind::KernelCompile,
                format!(
                    "NVRTC could not compile the model's CUDA C++: {}",
                    first_error(&log)
                ),
                "none in the spec: a spec TLC accepts that stops here is a bug in warpspec's CUDA lowering, worth reporting with the spec and this message",
            );
            return Ok(Err(b));
        }
        Err(e) => return Err(Stop::new(StopKind::Build, e.to_string())),
    };
    Ok(Ok((kernels, cache_dir)))
}

/// Searches with `kernels`, and hands a violation to the CPU runner for its trace
fn search(
    opts: &CheckOptions,
    report: &mut Draft,
    tc: &GpuToolchain,
    model: &Model,
    kernels: &warpspec_cuda::Kernels,
) -> Result<Stage, Stop> {
    let search_opts = options(opts)?;
    let ran = match warpspec_cuda::search::run(kernels, &search_opts) {
        Ok(s) => Ran::of(&model.meta, tc, &search_opts, s),
        Err(SearchError::Device(e)) => {
            let b = Blocker::new(
                Kind::Device,
                format!("the CUDA driver cannot run the search: {e}"),
                "install or update the NVIDIA driver so `nvidia-smi` lists the GPU",
            );
            return to_cpu(opts, report, vec![b]);
        }
        Err(SearchError::Load(e)) => {
            let b = Blocker::new(
                Kind::KernelCompile,
                format!("the CUDA driver could not load the model's kernels: {e}"),
                format!(
                    "set WARPSPEC_ARCH to this GPU's architecture if it is not {}, or update the NVIDIA driver to one that supports {}'s PTX",
                    tc.arch,
                    kernels.compiler()
                ),
            )
            .about(SubjectKind::Env, "WARPSPEC_ARCH");
            return to_cpu(opts, report, with_missing_nvrtc(&tc.build, b));
        }
        Err(SearchError::Capacity(e)) => {
            let b = Blocker::new(
                Kind::Capacity,
                e,
                "lower --slots or --frontier, or add --compact to keep the visited set in less memory",
            );
            return to_cpu(opts, report, vec![b]);
        }
        Err(SearchError::Stopped(msg)) => Ran {
            success: false,
            stdout: String::new(),
            stderr: format!("Error: {msg}"),
            seconds: 0.0,
        },
    };
    report.timings.run_s = ran.seconds;
    let parsed = parse_runner(ran.success, &ran.stdout, &ran.stderr);
    if let Some(stats) = parsed.verdict.stats() {
        report.timings.search_s = stats.search.seconds;
    }
    report.runner_log = parsed.log;
    report.runner = parsed.raw;
    let violation = matches!(
        parsed.verdict,
        Verdict::Violated { .. }
            | Verdict::Deadlock
            | Verdict::Error(EvalError::Invariant(_) | EvalError::EncodingOverflow(_))
    );
    Ok(if violation && !opts.no_trace {
        Stage::Then(
            Backend::Cpu,
            Some(Found {
                level: level_failures(&ran.stderr),
                verdict: parsed.verdict,
            }),
        )
    } else {
        Stage::Done(parsed.verdict)
    })
}

/// The search's options from the check's flags, with the runner's defaults
fn options(opts: &CheckOptions) -> Result<Options, Stop> {
    let spill = match &opts.spill {
        None => None,
        Some(s) => Some(SpillConfig {
            dir: s.dir.clone(),
            ram: match s.ram {
                Some(r) => r,
                None => warpspec_cuda::memory::available()
                    .map(|a| a / 2)
                    .ok_or_else(|| {
                        Stop::new(
                            StopKind::Usage,
                            "cannot read the memory available on this system",
                        )
                        .with_hint("pass --spill-ram")
                    })?,
            },
        }),
    };
    Ok(Options {
        slots: opts.slots.unwrap_or(DEFAULT_SLOTS),
        frontier: opts.frontier.unwrap_or(DEFAULT_FRONTIER),
        compact: opts.compact,
        spill,
        threads: opts.threads.count(),
        levels: false,
    })
}

/// NVRTC's first error line, which names the construct; the whole log is long
fn first_error(log: &str) -> &str {
    log.lines()
        .find(|l| l.contains("error"))
        .or_else(|| log.lines().find(|l| !l.trim().is_empty()))
        .unwrap_or("no log")
        .trim()
}

/// A finished search, in the runner's output formats
struct Ran {
    success: bool,
    /// The JSON summary line, when the search finished
    stdout: String,
    /// `Error: checker error: ...` when it stopped
    stderr: String,
    seconds: f64,
}

impl Ran {
    fn of(meta: &ModelMeta, tc: &GpuToolchain, o: &Options, s: Searched) -> Self {
        let seconds = s.setup_s + s.seconds;
        if let Some(stop) = s.stop {
            return Self {
                success: false,
                stdout: String::new(),
                stderr: format!("Error: {}", meta.stop_message(&stop)),
                seconds,
            };
        }
        let t = s.totals;
        let secs = s.seconds.max(1e-9);
        let mut extra = s.extra;
        extra["device"] = json!(format!("{} ({})", s.device, tc.arch));
        extra["slots"] = json!(o.slots);
        extra["frontier"] = json!(o.frontier);
        extra["setup_s"] = json!(s.setup_s);
        let summary = json!({
            "spec": meta.name, "mode": "gpu", "generated_model": true,
            "state_bytes": meta.words * 8, "init": meta.init_states(), "distinct": t.distinct,
            "generated_all": t.gen_all, "generated_in_model": t.gen_in,
            "depth": t.depth, "widest_level": t.widest, "seconds": s.seconds,
            "distinct_per_s": t.distinct as f64 / secs, "generated_per_s": t.gen_all as f64 / secs,
            "extra": extra,
        });
        Self {
            success: true,
            stdout: summary.to_string(),
            stderr: String::new(),
            seconds,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIOLATED: &str =
        "Error: \n   0: \u{1b}[91mchecker error: invariant violated: Inv\u{1b}[0m\n";

    fn found() -> Found {
        let verdict = Verdict::Violated {
            property: "Inv".into(),
        };
        Found {
            level: vec![verdict.clone()],
            verdict,
        }
    }

    #[test]
    fn a_traced_violation_keeps_the_gpu_verdict() {
        let cpu = parse_runner(false, r#"{"trace":[{"x":0},{"x":1}]}"#, VIOLATED);
        assert!(cpu.trace.is_some());
        let (v, notes) = found().settle(&cpu).expect("the searches agree");
        assert!(matches!(v, Verdict::Violated { ref property } if property == "Inv"));
        assert_eq!(
            notes,
            ["the CUDA search found the violation; the CPU runner reconstructed its trace"]
        );
    }

    #[test]
    fn a_trace_past_the_limit_keeps_the_runner_s_reason() {
        let limit = "no counterexample trace: the trace search passed --trace-limit (2 states)";
        let cpu = parse_runner(false, "", &format!("{limit}\n{VIOLATED}"));
        assert!(cpu.trace.is_none());
        let (v, notes) = found().settle(&cpu).expect("the searches agree");
        assert!(matches!(v, Verdict::Violated { ref property } if property == "Inv"));
        assert_eq!(
            notes,
            [
                "the CUDA search found the violation; the CPU runner, rerun for its trace, made none",
                limit
            ]
        );
    }

    #[test]
    fn another_failure_of_the_level_is_the_cpu_s_and_a_stranger_is_a_disagreement() {
        let mut f = found();
        f.level.push(Verdict::Deadlock);
        let cpu = parse_runner(false, "", "Error: \n   0: checker error: deadlock\n");
        let (v, notes) = f.settle(&cpu).expect("the deadlock is in the level");
        assert!(matches!(v, Verdict::Deadlock));
        assert!(
            notes[0].contains("met this failure first; the CPU runner, rerun"),
            "{notes:?}"
        );

        let err = found().settle(&cpu).expect_err("the level had no deadlock");
        assert!(err.message.contains("disagree"), "{}", err.message);
    }

    #[test]
    fn a_rerun_that_stops_first_keeps_the_gpu_verdict() {
        let overflow = Verdict::Error(EvalError::EncodingOverflow(OverflowSite::Next {
            action: None,
        }));
        let gpu = Found {
            level: vec![overflow.clone()],
            verdict: overflow,
        };
        // the CPU runner, out of memory, dies before it reaches the failure
        let cpu = parse_runner(false, "", "memory allocation of 68719476736 bytes failed\n");
        assert!(
            matches!(cpu.verdict, Verdict::Stopped(_)),
            "{:?}",
            cpu.verdict
        );
        let (v, notes) = gpu.settle(&cpu).expect("the GPU's verdict stands");
        assert!(
            matches!(
                v,
                Verdict::Error(EvalError::EncodingOverflow(OverflowSite::Next {
                    action: None
                }))
            ),
            "{v:?}"
        );
        assert_eq!(v.exit_code(), 75);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(
            notes[0]
                .contains("no counterexample trace: the CPU runner, rerun for it, stopped first: ")
                && notes[0].contains("memory allocation"),
            "{notes:?}"
        );
    }

    #[test]
    fn an_overflow_in_next_takes_the_action_the_cpu_trace_names() {
        let overflow = |action: Option<&str>| {
            Verdict::Error(EvalError::EncodingOverflow(OverflowSite::Next {
                action: action.map(String::from),
            }))
        };
        let gpu = Found {
            level: level_failures("Error: \n   0: checker error: encoding overflow\n"),
            verdict: overflow(None),
        };
        assert_eq!(
            format!("{:?}", gpu.level),
            format!("{:?}", [overflow(None)])
        );
        let cpu = parse_runner(
            false,
            r#"{"violation":{"kind":"encoding overflow","name":"Div"},"trace":[{"state":1,"action":"Initial predicate","vars":{"x":0}}]}"#,
            "Error: \n   0: checker error: encoding overflow\n",
        );
        let (v, notes) = gpu.settle(&cpu).expect("the searches agree");
        assert_eq!(format!("{v:?}"), format!("{:?}", overflow(Some("Div"))));
        assert_eq!(
            notes,
            ["the CUDA search found the violation; the CPU runner reconstructed its trace"]
        );
    }
}

//! The Metal backend on Apple silicon: the generator lowers the model to MSL
//! (`--emit-msl`), and warpspec-metal compiles and searches it in this process, so a check
//! needs neither rustc nor a toolchain beyond the OS
//!
//! The search reports through the runner's own formats (its JSON summary, and a
//! `checker error:` message on a stop), so `outcome::parse_runner` ranks a Metal result
//! exactly as it ranks a CPU or CUDA one

use std::path::Path;

use serde_json::json;
use warpspec_metal::bfs::{
    self, ERR_FRONTIER_FULL, ERR_TABLE_FULL, MAX_SLOTS_LOG2, MIN_SLOTS_LOG2, Options,
};
use warpspec_metal::runtime::{CompileError, Gpu as MetalGpu};
use warpspec_metal::{Model, ModelMeta};

use warpspec_lir::gpu::{Blocker, Kind, SubjectKind};

use crate::backend::{Backend, no_gpu_env};
use crate::check::{CheckOptions, describe, note_to};
use crate::eligibility::{Gpu, off_gpu};
use crate::outcome::{EvalError, Stop, StopKind, Verdict, parse_runner};
use crate::report::Draft;

/// The table a search starts with when `--slots` leaves it out: 2^22 slots (32 MiB), which
/// grows whenever it is half full. A small model then never allocates or clears
/// more than it needs
const START_SLOTS_LOG2: u32 = 22;
/// The CUDA driver's default frontier, 2^24 states a buffer
const DEFAULT_FRONTIER: u64 = 1 << 24;
/// Threads per threadgroup
const GROUP: usize = 256;

/// The Metal device's name, or why there is none
pub fn detect() -> Result<String, Blocker> {
    // WARPSPEC_NO_GPU forces the CPU, as it does for CUDA
    if let Some(b) = no_gpu_env() {
        return Err(b);
    }
    MetalGpu::new().map(|g| g.name()).map_err(|e| {
        Blocker::new(
            Kind::Device,
            format!("no Metal device ({e})"),
            "Metal checks need Apple silicon and macOS 15 or later",
        )
    })
}

/// The lowered model the generator wrote to `msl`, with its metadata beside it as .json; the
/// generator writes them only for a model its GPU eligibility leaves on Metal
pub fn load(msl: &Path) -> Result<Model, Stop> {
    let read = |p: &Path| {
        std::fs::read_to_string(p).map_err(|e| {
            Stop::new(
                StopKind::Generation,
                format!("read the MSL model {}: {e}", p.display()),
            )
        })
    };
    let bad = |e: serde_json::Error| {
        Stop::new(
            StopKind::Generation,
            format!("the MSL model's metadata: {e}"),
        )
    };
    let meta: ModelMeta = serde_json::from_str(&read(&msl.with_extension("json"))?).map_err(bad)?;
    Ok(Model {
        meta,
        msl: read(msl)?,
        defines: Vec::new(),
    })
}

/// A finished Metal search, in the runner's output formats
pub struct Ran {
    pub success: bool,
    /// The JSON summary line, when the search finished
    pub stdout: String,
    /// `Error: checker error: ...` when it stopped
    pub stderr: String,
    pub compile_s: f64,
    /// Setup and search
    pub run_s: f64,
    /// Restarts with a larger frontier
    pub notes: Vec<String>,
}

/// Compiles `model` and, unless `compile_only`, searches it; `slots` and `frontier` as the
/// flags give them. Without `--slots` the table starts small and grows in place as far as
/// Metal's working set allows; without `--frontier` a frontier that fills restarts the
/// search with fourfold buffers
pub fn run(
    model: &Model,
    slots: Option<u64>,
    frontier: Option<u64>,
    levels: bool,
    compile_only: bool,
) -> Result<Ran, Stop> {
    let gpu = MetalGpu::new().map_err(|e| Stop::new(StopKind::GpuUnavailable, format!("{e:#}")))?;
    if compile_only {
        let lib = gpu
            .compile(&model.source())
            .map_err(|e| Stop::new(StopKind::Build, format!("{e:#}")))?;
        return Ok(Ran {
            success: true,
            stdout: String::new(),
            stderr: String::new(),
            compile_s: lib.compile_s,
            run_s: 0.0,
            notes: Vec::new(),
        });
    }
    let state_bytes = 8 * model.meta.words as u64;
    let init = model.init_states() as u64;

    let fixed = match slots {
        // the table is a power of two; a count between two is rounded up
        Some(s) => {
            let k = s.next_power_of_two().trailing_zeros().max(MIN_SLOTS_LOG2);
            if k > MAX_SLOTS_LOG2 {
                return Err(Stop::new(
                    StopKind::Capacity,
                    format!("--slots: the Metal table holds at most 2^{MAX_SLOTS_LOG2} slots"),
                )
                .with_hint(format!("lower --slots to 2^{MAX_SLOTS_LOG2} or less")));
            }
            Some(k)
        }
        None => None,
    };
    let mut cap = frontier.unwrap_or(DEFAULT_FRONTIER.max(init.next_power_of_two()));
    // a growing table briefly holds the old table beside the new one, at most half its size
    let fits = |k: u32, cap: u64| {
        let table = 8u64 << k;
        let buf = cap.saturating_mul(state_bytes);
        let peak = if fixed.is_some() {
            table
        } else {
            table + table / 2
        };
        k <= MAX_SLOTS_LOG2
            && table <= gpu.max_buffer() as u64
            && buf <= gpu.max_buffer() as u64
            && peak.saturating_add(buf.saturating_mul(2)) <= gpu.working_set()
    };
    let k = fixed.unwrap_or(START_SLOTS_LOG2);
    if !fits(k, cap) {
        return Err(Stop::new(
            StopKind::Capacity,
            format!(
                "a 2^{k}-slot table and two {cap}-state frontiers exceed the GPU's {} GiB working set",
                gpu.working_set() >> 30
            ),
        )
        .with_hint("lower --slots or --frontier"));
    }

    let mut notes = Vec::new();
    let mut compile_s = 0.0;
    let mut run_s = 0.0;
    loop {
        let max_k = match fixed {
            Some(k) => k,
            None => (k..=MAX_SLOTS_LOG2)
                .rev()
                .find(|&m| fits(m, cap))
                .unwrap_or(k),
        };
        let opts = Options {
            slots_log2: k,
            frontier: cap,
            group: GROUP,
            levels,
            batch: bfs::BATCH,
            max_slots_log2: max_k,
            grow_load: 0.5,
        };
        let out = match bfs::run(model, &opts) {
            Ok(o) => o,
            Err(e) => {
                let msg = format!("{e:#}");
                return if e.downcast_ref::<CompileError>().is_some() {
                    Err(Stop::new(StopKind::Build, msg))
                } else {
                    // `frontier overflow: ...` and Metal's own failures, which the runner
                    // parser recognises by message as it does the CUDA driver's
                    Ok(Ran {
                        success: false,
                        stdout: String::new(),
                        stderr: format!("Error: {msg}"),
                        compile_s,
                        run_s,
                        notes,
                    })
                };
            }
        };
        compile_s += out.compile_s;
        run_s += out.setup_s + out.seconds;

        if let Some(stop) = out.stop {
            // a full frontier lost states the table holds, so only a restart redoes it; a
            // table that also filled starts over small and grows again
            let fills = ERR_FRONTIER_FULL | ERR_TABLE_FULL;
            let grow_front =
                stop.err & ERR_FRONTIER_FULL != 0 && stop.err & !fills == 0 && frontier.is_none();
            if grow_front && fits(k, cap * 4) {
                cap *= 4;
                notes.push(format!(
                    "the Metal search filled its frontier and restarted with {cap}-state frontiers"
                ));
                continue;
            }
            return Ok(Ran {
                success: false,
                stdout: String::new(),
                stderr: format!("Error: {}", model.meta.stop_message(&stop)),
                compile_s,
                run_s,
                notes,
            });
        }

        let t = out.totals;
        let secs = out.seconds.max(1e-9);
        let summary = json!({
            "spec": model.meta.name, "mode": "metal", "generated_model": true,
            "state_bytes": state_bytes, "init": init, "distinct": t.distinct,
            "generated_all": t.gen_all, "generated_in_model": t.gen_in,
            "depth": t.depth, "widest_level": t.widest, "seconds": out.seconds,
            "distinct_per_s": t.distinct as f64 / secs, "generated_per_s": t.gen_all as f64 / secs,
            "extra": {
                "device": out.device, "slots": 1u64 << out.slots_log2, "frontier": cap,
                "table_grows": out.grows,
                "compile_s": out.compile_s, "setup_s": out.setup_s, "gpu_s": out.gpu_s,
                "levels": out.per_level,
            },
        });
        return Ok(Ran {
            success: true,
            stdout: summary.to_string(),
            stderr: String::new(),
            compile_s,
            run_s,
            notes,
        });
    }
}

/// `backend`, or the CPU when it is Metal and a flag asks for what Metal does not support
/// yet; `--gpu` refuses the flag instead
pub fn unless_unsupported(
    opts: &CheckOptions,
    report: &mut Draft,
    backend: Backend,
) -> Result<Backend, Stop> {
    if !backend.is_metal() {
        return Ok(backend);
    }
    let mut blockers = Vec::new();
    if opts.compact.is_some() {
        blockers.push(
            Blocker::new(
                Kind::Mode,
                "the Metal backend does not support --compact yet",
                "drop --compact: without --slots, Metal's fingerprint table grows in place up to the GPU's working set",
            )
            .about(SubjectKind::Flag, "--compact"),
        );
    }
    if opts.spill.is_some() {
        blockers.push(
            Blocker::new(
                Kind::Mode,
                "the Metal backend does not support --spill yet",
                "drop --spill and --compact: Metal keeps the visited set in GPU memory only",
            )
            .about(SubjectKind::Flag, "--spill"),
        );
    }
    if blockers.is_empty() {
        return Ok(backend);
    }
    off_gpu(opts, report, Gpu::Metal, blockers)?;
    Ok(Backend::Cpu)
}

/// What the Metal search leaves for the rest of a check
pub enum Stage {
    /// The final verdict
    Done(Verdict),
    /// Go on with this backend, the CPU after a Metal search; with Metal's verdict when it
    /// found a violation whose counterexample trace the CPU runner reconstructs
    Then(Backend, Option<Verdict>),
}

/// Runs the Metal search of a check on `backend`, from the generator's lowering at `msl`,
/// which the check's GPU eligibility already cleared. Under the auto choice, MSL that Metal
/// fails to compile and tables too large for the GPU go to the CPU; `--gpu` refuses them
pub fn stage(
    opts: &CheckOptions,
    msl: &Path,
    report: &mut Draft,
    backend: Backend,
) -> Result<Stage, Stop> {
    if !backend.is_metal() {
        return Ok(Stage::Then(backend, None));
    }
    let model = load(msl)?;
    let ran = match run(&model, opts.slots, opts.frontier, false, opts.build_only) {
        // a lowering the MSL compiler refuses is the lowering's bug, which the CPU sidesteps
        Err(stop) if stop.kind == StopKind::Build => {
            let b = Blocker::new(
                Kind::KernelCompile,
                format!("Metal's compiler refused the model's MSL: {}", stop.message),
                "none in the spec: a spec TLC accepts that stops here is a bug in warpspec's MSL lowering, worth reporting with the spec",
            );
            off_gpu(opts, report, Gpu::Metal, vec![b])?;
            describe(report, opts, &Backend::Cpu);
            return Ok(Stage::Then(Backend::Cpu, None));
        }
        // the GPU's limit alone: the CPU keeps its table in host memory and ignores
        // --frontier, so the auto choice goes on there
        Err(stop) if stop.kind == StopKind::Capacity => {
            let set: Vec<&str> = [
                ("--slots", opts.slots.is_some()),
                ("--frontier", opts.frontier.is_some()),
            ]
            .into_iter()
            .filter_map(|(f, set)| set.then_some(f))
            .collect();
            let mut b = Blocker::new(
                Kind::Capacity,
                stop.message,
                stop.hint
                    .unwrap_or_else(|| "lower --slots or --frontier".into()),
            );
            // a lone flag is what sized past the GPU; with both, the reason names each size
            if let [f] = set[..] {
                b = b.about(SubjectKind::Flag, f);
            }
            off_gpu(opts, report, Gpu::Metal, vec![b])?;
            describe(report, opts, &Backend::Cpu);
            return Ok(Stage::Then(Backend::Cpu, None));
        }
        r => r?,
    };
    report.timings.build_s = ran.compile_s;
    if opts.build_only {
        note_to(
            report,
            opts,
            "Metal compiles the model in-process on every check, so --build-only only confirmed \
             that its MSL compiles; nothing was cached"
                .to_string(),
        );
        return Ok(Stage::Done(Verdict::Built));
    }
    report.timings.run_s = ran.run_s;
    for n in ran.notes {
        note_to(report, opts, n);
    }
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
            | Verdict::Error(EvalError::Invariant(_) | EvalError::EncodingOverflow(Some(_)))
    );
    Ok(if violation && !opts.no_trace {
        Stage::Then(Backend::Cpu, Some(parsed.verdict))
    } else {
        Stage::Done(parsed.verdict)
    })
}

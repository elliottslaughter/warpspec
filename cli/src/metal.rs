//! The Metal backend on Apple silicon: the generator lowers the model to MSL
//! (`--emit-msl`), and warpspec-metal compiles and searches it in this process, so a check
//! needs neither rustc nor a toolchain beyond the OS
//!
//! The search reports through the runner's own formats (its JSON summary, and a
//! `checker error:` message on a stop), so `outcome::parse_runner` ranks a Metal result
//! exactly as it ranks a CPU or CUDA one. A stop on a failed invariant or a deadlock is
//! traced on the GPU too (`warpspec_metal::trace`), and its states are decoded with the
//! layout the generator wrote beside the MSL, so a counterexample needs no rustc either

use std::path::Path;

use serde_json::json;
use warpspec_metal::bfs::{
    self, ERR_FRONTIER_FULL, ERR_TABLE_FULL, MAX_SLOTS_LOG2, MIN_SLOTS_LOG2, Options,
};
use warpspec_metal::runtime::{CompileError, Gpu as MetalGpu};
use warpspec_metal::trace::Tracer;
use warpspec_metal::{InvFailure, Model, ModelMeta};
use warpspec_trace::{DEFAULT_LIMIT, Failure, InvKind, Layout, Rendered};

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

/// How a model's states decode for its counterexample trace on the GPU
pub enum TraceLayout {
    /// As wide as the model's states
    Ready(Layout),
    /// Why the GPU cannot decode the states, which costs the trace but not the search
    Unavailable(String),
}

/// The metadata the generator writes beside the MSL
#[derive(serde::Deserialize)]
struct Meta {
    #[serde(flatten)]
    model: ModelMeta,
    /// How the model's states decode for a counterexample, parsed apart from the rest so a
    /// layout the decoder refuses leaves the search on Metal
    layout: Option<serde_json::Value>,
    /// Why the generator could not describe the layout, in its place
    layout_error: Option<String>,
}

/// The lowered model the generator wrote to `msl`, with how its states decode, from its
/// metadata beside it as .json; the generator writes them only for a model its GPU
/// eligibility leaves on Metal
pub fn load(msl: &Path) -> Result<(Model, TraceLayout), Stop> {
    let read = |p: &Path| {
        std::fs::read_to_string(p).map_err(|e| {
            Stop::new(
                StopKind::Generation,
                format!("read the MSL model {}: {e}", p.display()),
            )
        })
    };
    let bad_meta = |why: String| {
        Stop::new(
            StopKind::Generation,
            format!("the MSL model's metadata: {why}"),
        )
    };
    let meta: Meta = serde_json::from_str(&read(&msl.with_extension("json"))?)
        .map_err(|e| bad_meta(e.to_string()))?;
    let w = meta.model.words;
    // the kernels and the trace index states by these, so nothing past here re-checks them
    let wrong = if w == 0 {
        Some(format!("{w}-word states"))
    } else if !meta.model.init.len().is_multiple_of(w) {
        Some(format!(
            "{} words of initial states, not whole {w}-word states",
            meta.model.init.len()
        ))
    } else {
        None
    };
    if let Some(wrong) = wrong {
        return Err(bad_meta(wrong));
    }
    let layout = match (meta.layout, meta.layout_error) {
        (Some(l), None) => match serde_json::from_value::<Layout>(l) {
            Ok(l) if l.words() == w => TraceLayout::Ready(l),
            Ok(l) => {
                TraceLayout::Unavailable(format!("a {}-word layout for {w}-word states", l.words()))
            }
            Err(e) => TraceLayout::Unavailable(e.to_string()),
        },
        (None, Some(e)) => TraceLayout::Unavailable(e),
        (l, _) => {
            let has = if l.is_some() { "both" } else { "neither" };
            return Err(bad_meta(format!("{has} a layout and a layout_error")));
        }
    };
    let model = Model {
        meta: meta.model,
        msl: read(msl)?,
        defines: Vec::new(),
    };
    Ok((model, layout))
}

/// A finished Metal search, in the runner's output formats
pub struct Ran {
    pub success: bool,
    /// The JSON summary line, when the search finished
    pub stdout: String,
    /// `Error: checker error: ...` when it stopped
    pub stderr: String,
    /// Why the search stopped, when the kernels stopped it
    pub stop: Option<warpspec_metal::Stop>,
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
            stop: None,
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
                        stop: None,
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
                stop: Some(stop),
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
            stop: None,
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
    /// Go on with this backend, the CPU when Metal cannot check the model
    Then(Backend),
}

/// The failure a trace leads to, for a verdict that has one: a failed invariant names its
/// code, as the kernels reported it, or a deadlock
fn failure(meta: &ModelMeta, verdict: &Verdict, stop: &warpspec_metal::Stop) -> Option<Failure> {
    match verdict {
        Verdict::Violated { .. }
        | Verdict::Error(EvalError::Invariant(_) | EvalError::EncodingOverflow(Some(_))) => {
            let (kind, name) = match meta.inv_failure(stop.inv)? {
                InvFailure::Violated(n) => (InvKind::Violated, n),
                InvFailure::EvalError(n) => (InvKind::EvalError, n),
                InvFailure::Overflow(n) => (InvKind::Overflow, n),
            };
            Some(Failure::Invariant {
                code: stop.inv,
                kind,
                name,
            })
        }
        Verdict::Deadlock => Some(Failure::Deadlock),
        _ => None,
    }
}

/// The shortest counterexample to `failure`, found and decoded on the GPU with no rustc, or
/// the note saying why there is none and what to do about it
fn trace(
    model: &Model,
    layout: &TraceLayout,
    failure: &Failure,
    limit: u64,
) -> Result<Rendered, String> {
    let layout = match layout {
        TraceLayout::Ready(l) => l,
        TraceLayout::Unavailable(why) => {
            return Err(format!(
                "no counterexample trace: the GPU cannot decode this model's states ({why}); rerun with --cpu for the CPU runner's trace"
            ));
        }
    };
    fn kernels(e: impl std::fmt::Display) -> String {
        format!(
            "no counterexample trace: the GPU trace kernels failed ({e:#}); rerun with --cpu for the CPU runner's trace"
        )
    }
    let mut tracer = Tracer::new(model).map_err(kernels)?;
    let path = warpspec_trace::reconstruct(&mut tracer, failure.target(), limit).map_err(|e| {
        match e {
            warpspec_trace::search::Error::Limit(_) => format!(
                "no counterexample trace: {e}; rerun with a higher --trace-limit, which bounds the states the trace search keeps"
            ),
            warpspec_trace::search::Error::Unreached(_) => format!(
                "no counterexample trace: {e}, a bug in the GPU trace; rerun with --cpu for the CPU runner's trace"
            ),
            warpspec_trace::search::Error::Expand(e) => kernels(e),
        }
    })?;
    Ok(warpspec_trace::render(layout, &path, failure))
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
        return Ok(Stage::Then(backend));
    }
    let (model, layout) = load(msl)?;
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
            return Ok(Stage::Then(Backend::Cpu));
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
            return Ok(Stage::Then(Backend::Cpu));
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
    let failed = ran
        .stop
        .as_ref()
        .and_then(|stop| failure(&model.meta, &parsed.verdict, stop));
    if let Some(f) = failed.filter(|_| !opts.no_trace) {
        let start = std::time::Instant::now();
        // the trace is extra: Metal's verdict stands without it, as the CPU runner's does
        match trace(
            &model,
            &layout,
            &f,
            opts.trace_limit.unwrap_or(DEFAULT_LIMIT),
        ) {
            Ok(r) => {
                report.trace = r.json.get("trace").cloned();
                report.trace_text = Some(r.text.trim_end().to_string());
            }
            Err(note) => note_to(report, opts, note),
        }
        report.timings.run_s += start.elapsed().as_secs_f64();
    }
    Ok(Stage::Done(parsed.verdict))
}

//! The Metal backend on Apple silicon: the generator lowers the model to MSL
//! (`--emit-msl`), and warpspec-metal compiles and searches it in this process, so a check
//! needs neither rustc nor a toolchain beyond the OS
//!
//! The search reports through the runner's own formats (its JSON summary, and a
//! `checker error:` message on a stop), so `outcome::parse_runner` ranks a Metal result
//! exactly as it ranks a CPU or CUDA one. A stop on a failed invariant or a deadlock is
//! traced on the GPU too (`warpspec_metal::trace`), and its states are decoded with the
//! layout the generator wrote beside the MSL, so a counterexample needs no rustc either
//!
//! `--compact` and `--spill` run the compact search (`warpspec_metal::compact`), which keeps
//! the visited set in a compact set and, with `--spill`, spills it and the frontier to host
//! memory and files; its counterexamples come from the same GPU trace search

use std::path::Path;

use serde_json::json;
use warpspec_metal::bfs::{
    self, ERR_FRONTIER_FULL, ERR_TABLE_FULL, MAX_FRONTIER, MAX_SLOTS_LOG2, MIN_SLOTS_LOG2, Options,
};
use warpspec_metal::compact::{self, Full, Limit, MAX_CANDS, SpillOptions};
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
use crate::runner::Spill;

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

/// The capacity blocker for a `--frontier` past the most states the plain search's kernels
/// count, whatever memory the GPU has
fn frontier_too_large(f: u64) -> Option<Blocker> {
    (f > MAX_FRONTIER).then(|| {
        Blocker::new(
            Kind::Capacity,
            format!("--frontier {f}: the Metal frontier holds at most 2^32 - 1 states"),
            "lower --frontier to 2^32 - 1 or less",
        )
        .about(SubjectKind::Flag, "--frontier")
    })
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
            // past u64's last power of two is past any table too
            let k = s
                .checked_next_power_of_two()
                .map_or(64, u64::trailing_zeros)
                .max(MIN_SLOTS_LOG2);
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
    if let Some(b) = frontier.and_then(frontier_too_large) {
        return Err(Stop::new(StopKind::Capacity, b.reason).with_hint(b.hint));
    }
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
            && cap <= MAX_FRONTIER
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

/// The candidate buffer of a compact search when `--frontier` leaves it out, 2^24 states as
/// on CUDA
const DEFAULT_CANDS: u64 = 1 << 24;
/// Fewest buckets a compact set takes, model/cset.rs's `MIN_NB`
const MIN_BUCKETS: u64 = warpspec_metal::cset::MIN_NB;
/// A frontier chunk of a compact search is this fraction of the candidate buffer, so a
/// chunk's level-new successors mostly fit in one dispatch
const CHUNK_DIV: u64 = 8;

/// How a compact search ended
pub enum Compacted {
    /// It ran as far as the runner's formats report, a verdict or a stop
    Ran(Ran),
    /// It reached the compact set's or a buffer's limit mid-search. This is the check's own
    /// capacity stop, not a GPU too small for the flags, so the CPU does not take it over
    Limit(Stop),
    /// The flags size buffers past what the GPU holds, so it did not start; the blocker names
    /// the flag when one alone is to blame
    TooLarge(Blocker),
}

/// Compiles `model` with the compact kernels and, unless `compile_only`, searches it with a
/// compact set of `buckets` buckets, spilling past it when `spill` is given. `--frontier`
/// sizes the candidate buffer (a frontier chunk is an eighth of it) and `--slots` the level
/// table, four times the candidate buffer by default, so that device memory is fixed whatever
/// the level width
pub fn run_compact(
    model: &Model,
    buckets: u64,
    slots: Option<u64>,
    frontier: Option<u64>,
    spill: Option<&Spill>,
    compile_only: bool,
) -> Result<Compacted, Stop> {
    let usage = |m: String| Stop::new(StopKind::Usage, m);
    let gpu = MetalGpu::new().map_err(|e| Stop::new(StopKind::GpuUnavailable, format!("{e:#}")))?;
    if compile_only {
        let lib = gpu
            .compile(&model.compact_source())
            .map_err(|e| Stop::new(StopKind::Build, format!("{e:#}")))?;
        return Ok(Compacted::Ran(Ran {
            success: true,
            stdout: String::new(),
            stderr: String::new(),
            stop: None,
            compile_s: lib.compile_s,
            run_s: 0.0,
            notes: Vec::new(),
        }));
    }
    if !(MIN_BUCKETS..=1 << 32).contains(&buckets) {
        return Err(usage(format!(
            "--compact {buckets}: the compact set takes {MIN_BUCKETS} to 2^32 buckets"
        ))
        .with_hint(format!("pass --compact {MIN_BUCKETS} or more")));
    }
    let cands = frontier.unwrap_or(DEFAULT_CANDS).max(1);
    // log2 of the power of two at or above `n`, 64 when there is none in a u64
    let ceil_log2 = |n: u64| {
        n.checked_next_power_of_two()
            .map_or(64, u64::trailing_zeros)
    };
    let k = match slots {
        Some(s) => {
            let k = ceil_log2(s).max(MIN_SLOTS_LOG2);
            if k > MAX_SLOTS_LOG2 {
                return Ok(Compacted::TooLarge(
                    Blocker::new(
                        Kind::Capacity,
                        format!(
                            "--slots {s}: the Metal level table holds at most 2^{MAX_SLOTS_LOG2} slots"
                        ),
                        format!("lower --slots to 2^{MAX_SLOTS_LOG2} or less"),
                    )
                    .about(SubjectKind::Flag, "--slots"),
                ));
            }
            k
        }
        // four slots a candidate, as far as the table goes; a smaller table only splits spans
        None => ceil_log2(cands.saturating_mul(4)).clamp(MIN_SLOTS_LOG2, MAX_SLOTS_LOG2),
    };
    let opts = compact::Options {
        buckets,
        level_slots_log2: k,
        chunk: (cands / CHUNK_DIV).max(1),
        cands,
        group: GROUP,
        levels: false,
        spill: spill.map(|s| SpillOptions {
            dir: s.dir.clone(),
            ram: s.ram,
        }),
    };
    if cands > MAX_CANDS {
        return Ok(Compacted::TooLarge(
            Blocker::new(
                Kind::Capacity,
                format!(
                    "--frontier {cands}: under --compact the Metal candidate buffer holds at most 2^31 - 1 states"
                ),
                "lower --frontier to 2^31 - 1 or less",
            )
            .about(SubjectKind::Flag, "--frontier"),
        ));
    }
    let limits = Limits {
        max_buffer: gpu.max_buffer() as u64,
        working_set: gpu.working_set(),
        device: gpu.name(),
    };
    if let Err(b) = fits_compact(
        &limits,
        &opts,
        model.meta.words,
        slots.is_some(),
        frontier.is_some(),
    ) {
        return Ok(Compacted::TooLarge(b));
    }

    let out = match compact::run(model, &opts) {
        Ok(o) => o,
        Err(e) => {
            if let Some(limit) = e.downcast_ref::<Limit>() {
                return Ok(Compacted::Limit(limit_stop(limit, &opts)));
            }
            let msg = format!("{e:#}");
            return if e.downcast_ref::<CompileError>().is_some() {
                Err(Stop::new(StopKind::Build, msg))
            } else {
                // Metal's own failures, which the runner parser recognises by message as it
                // does the CUDA driver's
                Ok(Compacted::Ran(Ran {
                    success: false,
                    stdout: String::new(),
                    stderr: format!("Error: {msg}"),
                    stop: None,
                    compile_s: 0.0,
                    run_s: 0.0,
                    notes: Vec::new(),
                }))
            };
        }
    };
    let (compile_s, run_s) = (out.compile_s, out.setup_s + out.seconds);
    if let Some(stop) = out.stop {
        return Ok(Compacted::Ran(Ran {
            success: false,
            stdout: String::new(),
            stderr: format!("Error: {}", model.meta.stop_message(&stop)),
            stop: Some(stop),
            compile_s,
            run_s,
            notes: Vec::new(),
        }));
    }

    let t = out.totals;
    let g = out.geo;
    let secs = out.seconds.max(1e-9);
    let summary = json!({
        "spec": model.meta.name, "mode": "metal", "generated_model": true,
        "state_bytes": 8 * model.meta.words as u64, "init": model.init_states(), "distinct": t.distinct,
        "generated_all": t.gen_all, "generated_in_model": t.gen_in,
        "depth": t.depth, "widest_level": t.widest, "seconds": out.seconds,
        "distinct_per_s": t.distinct as f64 / secs, "generated_per_s": t.gen_all as f64 / secs,
        "extra": {
            "device": out.device, "level_slots": 1u64 << k, "chunk": opts.chunk,
            "candidates": cands, "compile_s": out.compile_s, "setup_s": out.setup_s,
            "gpu_s": out.gpu_s, "levels": out.per_level,
            "compact": {
                "buckets": g.nb, "entry_bits": g.wbits, "per_bucket": g.per, "bytes": g.bytes(),
                "bytes_per_state": g.bytes() as f64 / t.distinct.max(1) as f64,
            },
            "spill": out.spill,
        },
    });
    Ok(Compacted::Ran(Ran {
        success: true,
        stdout: summary.to_string(),
        stderr: String::new(),
        stop: None,
        compile_s,
        run_s,
        notes: Vec::new(),
    }))
}

/// The hint that names `--spill` when the search would keep only what the GPU holds
fn or_spill(opts: &compact::Options) -> &'static str {
    if opts.spill.is_some() {
        ""
    } else {
        ", or add --spill DIR to keep what the compact set cannot hold in host memory and files"
    }
}

/// What a GPU holds, apart from the device, so the sizing checks can be tested with any
struct Limits {
    /// Bytes one buffer may take
    max_buffer: u64,
    /// Bytes Metal recommends a process keeps resident
    working_set: u64,
    device: String,
}

/// Whether the buffers `opts` sizes fit Metal's one-buffer limit and the GPU's working set;
/// else a capacity blocker that names the buffer, the limit and the flag that sized it, given
/// whether `--slots` and `--frontier` were passed
fn fits_compact(
    gpu: &Limits,
    opts: &compact::Options,
    words: usize,
    slots: bool,
    frontier: bool,
) -> Result<(), Blocker> {
    let mib = |b: u64| b >> 20;
    let state = 8 * words as u64;
    let set = opts.buckets.saturating_mul(64);
    let level = 8u64 << opts.level_slots_log2;
    let cand = opts.cands.saturating_mul(state);
    let max_buf = gpu.max_buffer;
    let device = &gpu.device;
    let one = |what: String, bytes: u64, hint: String, flag: Option<&str>| {
        let b = Blocker::new(
            Kind::Capacity,
            format!(
                "{what} takes {} MiB, more than the {} MiB Metal allows in one buffer on {device}",
                mib(bytes),
                mib(max_buf)
            ),
            hint,
        );
        Err(match flag {
            Some(f) => b.about(SubjectKind::Flag, f),
            None => b,
        })
    };
    if set > max_buf {
        return one(
            format!(
                "--compact {}: a compact set of {} buckets",
                opts.buckets, opts.buckets
            ),
            set,
            format!(
                "lower --compact to at most {} buckets{}",
                max_buf / 64,
                or_spill(opts)
            ),
            Some("--compact"),
        );
    }
    if level > max_buf {
        // without --slots the level table is four times the candidate buffer
        let (flag, hint) = match (slots, frontier) {
            (true, _) => (
                "--slots",
                format!("lower --slots to at most {}", max_buf / 8),
            ),
            (false, true) => (
                "--frontier",
                "lower --frontier, or pass a smaller --slots".to_string(),
            ),
            (false, false) => ("--slots", format!("pass --slots {} or less", max_buf / 8)),
        };
        return one(
            format!("a level table of 2^{} slots", opts.level_slots_log2),
            level,
            hint,
            (slots || frontier).then_some(flag),
        );
    }
    if cand > max_buf {
        return one(
            format!(
                "--frontier {}: a candidate buffer of {} states",
                opts.cands, opts.cands
            ),
            cand,
            format!("lower --frontier to at most {}", max_buf / state),
            frontier.then_some("--frontier"),
        );
    }
    let need = opts.device_bytes(words);
    let ws = gpu.working_set;
    if need > ws {
        let rest = need - set;
        let hint = if rest < ws {
            format!(
                "lower --compact to at most {} buckets{}, or lower --frontier or --slots",
                (ws - rest) / 64,
                or_spill(opts)
            )
        } else {
            "lower --frontier or --slots".to_string()
        };
        // several buffers share the working set, so no one flag is to blame
        return Err(Blocker::new(
            Kind::Capacity,
            format!(
                "the compact set ({} MiB), level table ({} MiB) and candidate and frontier buffers ({} MiB) take {} MiB, more than the {} MiB working set Metal recommends for {device}",
                mib(set),
                mib(level),
                mib(rest - level),
                mib(need),
                mib(ws)
            ),
            hint,
        ));
    }
    Ok(())
}

/// The stop for a buffer limit the compact search reached, naming the flag that sizes it
fn limit_stop(limit: &Limit, opts: &compact::Options) -> Stop {
    match *limit {
        Limit::Span(Full::Candidates) => Stop::new(
            StopKind::Capacity,
            format!(
                "one state has more new successors than the Metal candidate buffer holds ({} states)",
                opts.cands
            ),
        )
        .with_hint(format!(
            "raise --frontier above {} (under --compact it sizes the candidate buffer)",
            opts.cands
        )),
        Limit::Span(Full::LevelTable) => Stop::new(
            StopKind::Capacity,
            format!(
                "one state's successors fill the Metal level table (2^{} slots)",
                opts.level_slots_log2
            ),
        )
        .with_hint(format!(
            "raise --slots above 2^{} (under --compact it sizes the level table)",
            opts.level_slots_log2
        )),
        Limit::SetFull { cap, buckets, .. } => {
            Stop::new(StopKind::Capacity, limit.to_string().replace("checker error: ", ""))
                .with_hint(format!(
                    "raise --compact above {buckets} buckets, which hold at most {cap} states{}",
                    or_spill(opts)
                ))
        }
    }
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
    let ran = match opts.compact {
        Some(buckets) => match run_compact(
            &model,
            buckets,
            opts.slots,
            opts.frontier,
            opts.spill.as_ref(),
            opts.build_only,
        ) {
            Ok(Compacted::Ran(r)) => Ok(r),
            Ok(Compacted::Limit(stop)) => return Err(stop),
            // the GPU's limit alone, as for the plain search below
            Ok(Compacted::TooLarge(b)) => {
                off_gpu(opts, report, Gpu::Metal, vec![b])?;
                describe(report, opts, &Backend::Cpu);
                return Ok(Stage::Then(Backend::Cpu));
            }
            Err(stop) => Err(stop),
        },
        None => match opts.frontier.and_then(frontier_too_large) {
            Some(b) => {
                off_gpu(opts, report, Gpu::Metal, vec![b])?;
                describe(report, opts, &Backend::Cpu);
                return Ok(Stage::Then(Backend::Cpu));
            }
            None => run(&model, opts.slots, opts.frontier, false, opts.build_only),
        },
    };
    let ran = match ran {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// An M4 Pro's limits: 28 GiB a buffer, a 36 GiB working set
    fn m4_pro() -> Limits {
        Limits {
            max_buffer: 28 << 30,
            working_set: 36 << 30,
            device: "Apple M4 Pro".into(),
        }
    }

    fn sized(buckets: u64, level_slots_log2: u32, cands: u64) -> compact::Options {
        compact::Options {
            buckets,
            level_slots_log2,
            chunk: cands / CHUNK_DIV,
            cands,
            group: GROUP,
            levels: false,
            spill: None,
        }
    }

    fn subject(b: &Blocker) -> Option<&str> {
        b.subject.as_ref().map(|s| s.name.as_str())
    }

    /// Each buffer past one Metal buffer names the flag that sized it, and a sum past the
    /// working set names none, since every flag adds to it
    #[test]
    fn compact_sizing_names_the_flag_past_the_gpus_limits() {
        let gpu = m4_pro();
        assert!(fits_compact(&gpu, &sized(1 << 24, 26, 1 << 24), 2, false, false).is_ok());

        let set = fits_compact(&gpu, &sized(1 << 32, 26, 1 << 24), 2, false, false).unwrap_err();
        assert_eq!(subject(&set), Some("--compact"));
        assert!(
            set.hint
                .contains("lower --compact to at most 469762048 buckets"),
            "{}",
            set.hint
        );
        assert!(set.hint.contains("--spill DIR"), "{}", set.hint);

        let level = fits_compact(&gpu, &sized(16, 32, 1 << 24), 1, true, false).unwrap_err();
        assert_eq!(subject(&level), Some("--slots"));
        // without --slots, --frontier sized the level table
        let level = fits_compact(&gpu, &sized(16, 32, 1 << 30), 1, false, true).unwrap_err();
        assert_eq!(subject(&level), Some("--frontier"));

        let cand = fits_compact(&gpu, &sized(16, 26, 1 << 30), 8, false, true).unwrap_err();
        assert_eq!(subject(&cand), Some("--frontier"));
        assert!(cand.reason.contains("candidate buffer"), "{}", cand.reason);

        // a 16 GiB set and 8 GiB candidate and miss buffers each fit a buffer, but the 37.5
        // GiB they take with the rest do not fit the working set
        let sum = fits_compact(&gpu, &sized(1 << 28, 26, 1 << 28), 4, false, true).unwrap_err();
        assert_eq!(subject(&sum), None);
        assert!(sum.reason.contains("working set"), "{}", sum.reason);
    }

    /// The count limits hold whatever memory the GPU has
    #[test]
    fn frontier_past_the_kernels_counts_is_refused() {
        assert!(frontier_too_large(MAX_FRONTIER).is_none());
        let b = frontier_too_large(MAX_FRONTIER + 1).expect("past the count");
        assert_eq!(subject(&b), Some("--frontier"));
    }
}

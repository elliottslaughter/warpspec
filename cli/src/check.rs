//! `warpspec check`: generate, compile (cached) and run, collecting everything into a report

use std::num::{NonZeroU32, NonZeroUsize};
use std::path::{Path, PathBuf};
use std::time::Instant;

use warpspec_lir::Dialect;
use warpspec_lir::gpu::{Blocker, Kind, SubjectKind};

use crate::backend::{Backend, BackendChoice, GpuSetup};
use crate::cache::{self, Cache};
use crate::cc_toolchain;
use crate::eligibility::{self, Gpu};
use crate::generator::{self, GenFlags, Generated};
use crate::nvrtc_install;
use crate::outcome::{Failure, Stop, StopKind, Verdict, parse_runner};
use crate::report::{CacheInfo, Draft, Mode, Report, Simulation};
use crate::runner::{self, BuildError, BuildPlan, RunPlan, Search, Simulate};
use crate::runtime;

/// `--threads`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Threads {
    Auto,
    Fixed(NonZeroUsize),
}

impl Threads {
    pub fn count(self) -> usize {
        match self {
            Self::Fixed(n) => n.get(),
            Self::Auto => std::thread::available_parallelism().map_or(1, NonZeroUsize::get),
        }
    }
}

pub fn parse_threads(s: &str) -> Result<Threads, String> {
    if s == "auto" {
        return Ok(Threads::Auto);
    }
    s.parse::<NonZeroUsize>()
        .map(Threads::Fixed)
        .map_err(|_| format!("expected a positive thread count or `auto`, not {s:?}"))
}

/// A positive count written as a number or as `2^k`
pub fn parse_count(s: &str) -> Result<u64, String> {
    let n = match s.split_once('^') {
        Some(("2", k)) => k
            .parse::<u32>()
            .ok()
            .and_then(|k| 1u64.checked_shl(k).filter(|_| k < 64)),
        Some(_) => None,
        None => s.replace('_', "").parse::<u64>().ok(),
    };
    n.filter(|&n| n > 0)
        .ok_or_else(|| format!("expected a positive number or 2^k, not {s:?}"))
}

/// The most slots a fingerprint table can index: `slot_of` scales a fingerprint's high 32
/// bits by the slot count, so slots past 2^32 would never be used (and the product overflows)
pub const MAX_SLOTS: u64 = 1 << 32;

/// `--slots`: a count as [`parse_count`] reads it, from 1 to 2^32
pub fn parse_slots(s: &str) -> Result<u64, String> {
    let n = parse_count(s)?;
    if n > MAX_SLOTS {
        return Err(format!(
            "a fingerprint table holds at most 2^32 slots (32 GiB), not {s}"
        ));
    }
    Ok(n)
}

/// `--dfid`'s bound: the most states a behavior may have, at least 1. TLC's `-dfid 0` checks
/// the initial states as `-dfid 1` does, so 0 is refused rather than given a meaning of its own
pub fn parse_depth(s: &str) -> Result<NonZeroU32, String> {
    s.parse::<NonZeroU32>()
        .map_err(|_| format!("expected the most states a behavior may have, 1 or more, not {s:?}"))
}

/// A byte count such as `0`, `4096`, `512M`, `64G` or `1TiB`
pub fn parse_bytes(s: &str) -> Result<u64, String> {
    let t = s.trim();
    let t = t
        .strip_suffix("iB")
        .or_else(|| t.strip_suffix('B'))
        .unwrap_or(t);
    let (num, shift) = match t.chars().last() {
        Some('K' | 'k') => (&t[..t.len() - 1], 10),
        Some('M' | 'm') => (&t[..t.len() - 1], 20),
        Some('G' | 'g') => (&t[..t.len() - 1], 30),
        Some('T' | 't') => (&t[..t.len() - 1], 40),
        _ => (t, 0),
    };
    num.replace('_', "")
        .parse::<u64>()
        .ok()
        .and_then(|n| n.checked_mul(1 << shift))
        .ok_or_else(|| format!("expected a byte count such as 512M or 64G, not {s:?}"))
}

/// A seed for a simulation that names none: 53 bits, so a JSON reader that holds numbers as
/// doubles reads it back exactly
pub fn random_seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::hash::RandomState::new().build_hasher();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    h.write_u128(now.map_or(0, |d| d.as_nanos()));
    h.finish() & ((1 << 53) - 1)
}

pub struct CheckOptions {
    pub spec: PathBuf,
    pub cfg: Option<PathBuf>,
    pub backend: BackendChoice,
    /// `--simulate`: walk random behaviors instead of searching every state; the BFS sizing
    /// options are `None` alongside it
    pub simulate: Option<Simulate>,
    pub threads: Threads,
    pub slots: Option<u64>,
    pub compact: Option<u64>,
    /// GPU frontier buffer capacity in states; the runner's default when `None`
    pub frontier: Option<u64>,
    /// `--spill`, which needs `compact`
    pub spill: Option<runner::Spill>,
    /// `--checkpoint` and `--recover`, which run on the CPU
    pub checkpoint: Option<runner::Checkpoint>,
    pub generator: GenFlags,
    /// `--dfid`: search depth first to behaviors of at most this many states
    pub dfid: Option<NonZeroU32>,
    /// Report no deadlock whatever the cfg says, a runner flag that keeps the cache key
    pub no_deadlock: bool,
    pub no_trace: bool,
    pub trace_limit: Option<u64>,
    /// `--continue`: search on past every failure and report them all
    pub continue_search: bool,
    pub cache_dir: Option<PathBuf>,
    pub no_cache: bool,
    /// Compile and cache the runner without running it
    pub build_only: bool,
    /// `--install-nvrtc`: download NVRTC from NVIDIA, when none is found, without asking
    pub install_nvrtc: bool,
    /// Progress lines on stderr
    pub progress: bool,
}

/// The spec and cfg, absolute and checked to exist
#[derive(Clone, Debug)]
pub struct Inputs {
    pub spec: PathBuf,
    pub cfg: PathBuf,
}

impl Inputs {
    /// `cfg`, or the .cfg named like the spec beside it
    pub fn resolve(spec: &Path, cfg: Option<&Path>) -> Result<Self, Stop> {
        let usage = |m: String| Stop::new(StopKind::Usage, m);
        if !spec.is_file() {
            return Err(usage(format!("spec {} not found", spec.display())));
        }
        if spec.extension().is_none_or(|e| e != "tla") {
            return Err(usage(format!("spec {} is not a .tla file", spec.display())));
        }
        let spec =
            std::path::absolute(spec).map_err(|e| usage(format!("{}: {e}", spec.display())))?;
        let cfg = match cfg {
            Some(c) if c.is_file() => c.to_path_buf(),
            Some(c) => return Err(usage(format!("config {} not found", c.display()))),
            None => {
                let c = spec.with_extension("cfg");
                if !c.is_file() {
                    return Err(usage(format!(
                        "no config given and {} does not exist",
                        c.display()
                    ))
                    .with_hint("pass the .cfg as the second argument"));
                }
                c
            }
        };
        let cfg =
            std::path::absolute(&cfg).map_err(|e| usage(format!("{}: {e}", cfg.display())))?;
        Ok(Self { spec, cfg })
    }
}

/// Runs a whole check; every failure ends up as the report's verdict
pub fn run(opts: CheckOptions) -> Report {
    let start = Instant::now();
    let mut draft = Draft::new(Some(&opts.spec));
    draft.mode = match (opts.simulate, opts.dfid) {
        (Some(_), _) => Mode::Simulate,
        (None, Some(_)) => Mode::Dfid,
        (None, None) => Mode::Exhaustive,
    };
    let verdict = run_into(&opts, &mut draft).unwrap_or_else(Verdict::Stopped);
    draft.timings.total_s = start.elapsed().as_secs_f64();
    Report { draft, verdict }
}

fn run_into(opts: &CheckOptions, report: &mut Draft) -> Result<Verdict, Stop> {
    let usage = |m: String| Stop::new(StopKind::Usage, m);
    report.simulation = opts.simulate.map(|plan| Simulation { plan, run: None });
    let inputs = Inputs::resolve(&opts.spec, opts.cfg.as_deref())?;
    report.spec = Some(inputs.spec.clone());
    report.cfg = Some(inputs.cfg.clone());
    if let Some(dir) = opts.generator.libs.iter().find(|d| !d.is_dir()) {
        return Err(usage(format!("--lib {} is not a directory", dir.display())));
    }
    let gen_bin = generator::locate()?;
    let cache = Cache::locate(opts.cache_dir.as_deref()).map_err(|e| usage(format!("{e:#}")))?;
    let tree = runtime::shared(&cache).map_err(|e| Stop::new(StopKind::Build, format!("{e:#}")))?;

    report.continue_search = opts.continue_search;
    // checkpoints save the CPU search, so the default backend is the CPU's
    let (backend, note) = match opts.simulate {
        Some(_) => simulation_backend(opts.backend)?,
        None => {
            let choice = match (backend_choice(opts, report)?, &opts.checkpoint) {
                (BackendChoice::Auto, Some(_)) => BackendChoice::Cpu,
                (b, _) => b,
            };
            let setup = GpuSetup {
                cache_root: &cache.root,
                nvrtc: nvrtc_consent(
                    opts,
                    std::env::var("WARPSPEC_INSTALL_NVRTC").ok().as_deref(),
                    cc_toolchain::interactive(),
                ),
                progress: opts.progress,
            };
            let backend = match Backend::resolve(choice, setup) {
                Ok(b) => b,
                Err((gpu, missing)) => {
                    eligibility::off_gpu(opts, report, gpu, vec![missing])?;
                    Backend::Cpu
                }
            };
            (backend, None)
        }
    };
    if let Some(n) = note {
        note_to(report, opts, n);
    }
    let backend = eligibility::unless_unsupported(opts, report, backend)?;
    if matches!(backend, Backend::Cpu) && opts.frontier.is_some() {
        // only the auto choice gets here: clap refuses --frontier with --cpu
        let n = "--frontier sizes the GPU frontier; the CPU run ignores it".to_string();
        if opts.progress {
            eprintln!("warpspec: note: {n}");
        }
        report.notes.push(n);
    }
    describe(report, opts, &backend);
    if opts.dfid.is_some() && matches!(opts.threads, Threads::Fixed(n) if n.get() > 1) {
        note_to(
            report,
            opts,
            "--dfid searches on one thread, as TLC's -dfid does; --threads is ignored".to_string(),
        );
    }

    // a recorded generation whose model is still cached stands in for the generator when
    // the inputs are unchanged; otherwise it writes into scratch space and the cache is keyed
    // on what came out, which covers every module and flag it read
    let scratch = cache.scratch("gen").map_err(|e| usage(format!("{e:#}")))?;
    let out = scratch.path().join("model.rs");
    let msl = scratch.path().join("model.metal");
    let cu = scratch.path().join("model.cu");
    let eligible = scratch.path().join("gpu.json");
    // a check that lowers the model reads the lowering, which only a generator run writes
    let lowering = match &backend {
        _ if backend.is_metal() => Some((Dialect::Msl, msl.as_path())),
        Backend::Gpu(tc) if tc.oxide().is_none() => Some((Dialect::Cuda, cu.as_path())),
        _ => None,
    };
    let input_key = || {
        generator::input_key(
            &gen_bin,
            &inputs.spec,
            &inputs.cfg,
            &opts.generator,
            &tree.modules_dir(),
        )
    };
    let before = (!opts.no_cache && lowering.is_none())
        .then(input_key)
        .flatten();
    let recorded = before
        .as_ref()
        .and_then(|k| cache.recorded(&k.key))
        .and_then(|g| {
            let model = cache
                .model_dir(&model_key(&recorded_arch(&backend, &g)?, &g.digest))
                .join("model.rs");
            model.is_file().then_some((g, model))
        });
    let inputs_hit = recorded.is_some();
    // the model the cache stores for each runner it builds: the generator's output, or the
    // copy a recorded generation found
    let (generated, model_src) = match recorded {
        Some((g, model)) => (g, model),
        None => match generator::generate(
            &gen_bin,
            &inputs.spec,
            &inputs.cfg,
            &out,
            backend.gpu().is_some().then_some(eligible.as_path()),
            lowering,
            &opts.generator,
            &tree.modules_dir(),
        ) {
            Ok(g) => (g, out.clone()),
            Err(verdict) => return Ok(verdict),
        },
    };
    // the record only saves the next check the generator run, so failing to write it fails
    // nothing. Inputs that changed while the generator ran may not be what it read, so the
    // key must still match afterwards
    if let (Some(k), false) = (&before, inputs_hit)
        && input_key().as_ref() == Some(k)
    {
        let _ = cache.record(&k.key, &generated);
    }
    report.timings.generate_s = generated.seconds;
    // the summary states the cfg's deadlock check, which --no-deadlock overrides at run time
    report.model_summary = generated.summary.as_ref().map(|s| {
        if opts.no_deadlock {
            s.replace(
                "deadlock check true",
                "deadlock check false (--no-deadlock)",
            )
        } else {
            s.clone()
        }
    });
    for n in &generated.notes {
        if opts.progress {
            eprintln!("warpspec: note: {n}");
        }
        report.notes.push(n.clone());
    }
    for a in &generated.unchecked_assumptions {
        if opts.progress {
            eprintln!("warpspec: note: {a}");
        }
    }
    report.unchecked_assumptions = generated.unchecked_assumptions.clone();

    // what keeps the model off its GPU (liveness PROPERTIES, what the lowering refused) sends
    // it to the CPU before anything is built for the GPU
    let backend = match backend.gpu() {
        Some(gpu) => {
            let blockers = generated
                .gpu_blockers
                .clone()
                .expect("a GPU check's generation, run or recorded, holds its blockers");
            if blockers.is_empty() {
                backend
            } else {
                eligibility::off_gpu(opts, report, gpu, blockers)?;
                describe(report, opts, &Backend::Cpu);
                Backend::Cpu
            }
        }
        None => backend,
    };

    // the Metal search, and its counterexample trace, need no runner; the NVRTC search needs
    // the CPU one only to reconstruct the trace of a violation it found, with its verdict in
    // hand
    #[cfg(all(feature = "metal", target_os = "macos"))]
    let backend = match crate::metal::stage(opts, &msl, report, backend)? {
        crate::metal::Stage::Done(v) => return Ok(v),
        crate::metal::Stage::Then(b) => b,
    };
    let (backend, cuda_found) = match crate::cuda::stage(opts, &cu, report, backend, &cache)? {
        crate::cuda::Stage::Done(v) => return Ok(v),
        crate::cuda::Stage::Then(b, f) => (b, f),
    };

    // cuda-oxide's refusal of the kernels is the GPU's limit, so the CPU runner builds instead
    let mut backend = backend;
    let (built, key, model_dir) = loop {
        let arch = runner_arch(&backend).expect("the Metal stage hands over to the CPU");
        let key = model_key(&arch, &generated.digest);
        let model_dir = if opts.no_cache {
            scratch.path().to_path_buf()
        } else {
            cache.model_dir(&key)
        };
        let stored = model_dir.join("model.rs");
        if !opts.no_cache {
            std::fs::create_dir_all(&model_dir).map_err(|e| {
                Stop::new(
                    StopKind::Build,
                    format!("create {}: {e}", model_dir.display()),
                )
            })?;
            if !stored.is_file() {
                cache::copy_atomic(&model_src, &stored)
                    .map_err(|e| Stop::new(StopKind::Build, format!("{e:#}")))?;
            }
            let _ = std::fs::write(
                model_dir.join("source.txt"),
                format!("{}\n{}\n", inputs.spec.display(), inputs.cfg.display()),
            );
        }

        let gpu = match &backend {
            Backend::Gpu(tc) => Some(tc),
            _ => None,
        };
        let built = runner::ensure(&BuildPlan {
            cache: &cache,
            tree: &tree,
            model_dir: &model_dir,
            gpu,
            progress: opts.progress,
        });
        match (built, &cuda_found) {
            (Ok(b), _) => break (b, key, model_dir),
            (Err(BuildError::Kernels(stop)), _) => {
                let b = Blocker::new(
                    Kind::KernelCompile,
                    format!(
                        "cuda-oxide could not compile the model's kernels: {}",
                        stop.message
                    ),
                    "none in the spec: a spec TLC accepts that stops here is a bug in warpspec's CUDA kernels or toolchain, worth reporting with the spec and this message",
                );
                eligibility::off_gpu(opts, report, Gpu::Cuda, vec![b])?;
                backend = Backend::Cpu;
                describe(report, opts, &backend);
            }
            // the trace is extra: the GPU's verdict stands without it
            (Err(BuildError::Other(e)), Some(found)) => {
                note_to(
                    report,
                    opts,
                    format!(
                        "no counterexample trace: the CPU runner that reconstructs it did not build: {e}"
                    ),
                );
                return Ok(found.verdict.clone());
            }
            (Err(BuildError::Other(e)), None) => return Err(e),
        }
    };
    let gpu = matches!(backend, Backend::Gpu(_));
    report.cache = Some(CacheInfo {
        key: key.clone(),
        inputs_hit,
        hit: built.cached,
        dir: (!opts.no_cache).then(|| model_dir.clone()),
    });
    report.timings.build_s = built.build_seconds;

    if opts.build_only {
        return Ok(Verdict::Built);
    }

    let plan = run_plan(opts, gpu);
    let output = match (runner::run(&built.path, &plan), &cuda_found) {
        (Ok(o), _) => o,
        // the trace is extra: the GPU's verdict stands without it
        (Err(e), Some(found)) => {
            note_to(
                report,
                opts,
                format!(
                    "no counterexample trace: the CPU runner that reconstructs it did not run: {}",
                    e.message
                ),
            );
            return Ok(found.verdict.clone());
        }
        (Err(e), None) => return Err(e),
    };
    let mut parsed = parse_runner(output.success, &output.stdout, &output.stderr);
    if opts.continue_search {
        continued(report, opts, &mut parsed.verdict);
    }
    // a CUDA check reran the CPU runner for the trace, and keeps the GPU search's log
    let settled = cuda_found.map(|f| f.settle(&parsed)).transpose()?;
    report.trace = parsed.trace;
    report.lasso_trace = parsed.lasso_trace;
    report.trace_text = parsed.trace_text;
    if let Some((verdict, notes)) = settled {
        for n in notes {
            note_to(report, opts, n);
        }
        return Ok(verdict);
    }
    report.timings.run_s = output.seconds;
    if let Some(stats) = parsed.verdict.stats() {
        report.timings.search_s = stats.search.seconds;
    }
    if let (Some(sim), Some(run)) = (report.simulation.as_mut(), parsed.simulation) {
        report.timings.search_s = run.seconds;
        sim.run = Some(run);
    }
    report.runner_log = parsed.log;
    report.runner = parsed.raw;
    Ok(parsed.verdict)
}

/// The backend `opts` may run on: `--continue` searches on the CPU alone, as the GPU
/// searches stop at the first failure
fn backend_choice(opts: &CheckOptions, report: &mut Draft) -> Result<BackendChoice, Stop> {
    if !opts.continue_search {
        return Ok(opts.backend);
    }
    let usage = |m: &str, hint: &str| Err(Stop::new(StopKind::Usage, m).with_hint(hint));
    if opts.backend == BackendChoice::Gpu {
        let b = Blocker::new(
            Kind::Mode,
            "--continue searches on the CPU; the GPU searches stop at the first violation",
            "drop --continue to stop at the first violation on the GPU",
        )
        .about(SubjectKind::Flag, "--continue");
        return Err(eligibility::refuse(opts, report, Gpu::of_build(), vec![b]));
    }
    if opts.compact.is_some() {
        return usage(
            "--continue keeps the visited set in the fingerprint table, not the compact set",
            "drop --compact and size the table with --slots",
        );
    }
    Ok(BackendChoice::Cpu)
}

/// What a `--continue` verdict adds: the search's own capacity hint, and a note when a
/// successor it could not build left states unreached
fn continued(report: &mut Draft, opts: &CheckOptions, verdict: &mut Verdict) {
    match verdict {
        Verdict::Stopped(s) if s.kind == StopKind::Capacity => {
            s.hint = Some(
                "raise --slots; --continue keeps every state in the fingerprint table".to_string(),
            );
        }
        Verdict::Violations { found, .. }
            if found
                .all()
                .iter()
                .any(|f| f.failure == Failure::EncodingOverflow(None)) =>
        {
            note_to(
                report,
                opts,
                "a successor overflowed the state encoding or failed to evaluate, so the search skipped it and the states only it leads to; the totals and counts cover the states reached".to_string(),
            );
        }
        _ => {}
    }
}

/// The backend a simulation runs on: the CPU, as no GPU backend walks random behaviors yet.
/// The default backend says so in a note, and `--gpu` refuses
fn simulation_backend(choice: BackendChoice) -> Result<(Backend, Option<String>), Stop> {
    match choice {
        BackendChoice::Cpu => Ok((Backend::Cpu, None)),
        BackendChoice::Auto => Ok((
            Backend::Cpu,
            Some(
                "simulating on the CPU: --simulate has no GPU kernels yet (--cpu skips this note)"
                    .to_string(),
            ),
        )),
        BackendChoice::Gpu => Err(Stop::new(
            StopKind::Usage,
            "--gpu: --simulate has no GPU kernels yet, so a simulation runs on the CPU only",
        )
        .with_hint("drop --gpu or pass --cpu to run the simulation on the CPU")),
    }
}

/// The cache's name for the runner a backend builds; Metal searches without one
fn runner_arch(backend: &Backend) -> Option<String> {
    match backend {
        Backend::Cpu => Some("cpu".to_string()),
        Backend::Gpu(tc) => Some(format!("gpu-{}", tc.arch)),
        #[cfg(all(feature = "metal", target_os = "macos"))]
        Backend::Metal(_) => None,
    }
}

/// The runner a recorded generation's model is cached for: the backend's, or the CPU's when
/// the recorded blockers keep the model off the GPU. None when the record cannot stand in for
/// this check's generator run: Metal reads the MSL lowering, and a GPU check its blockers
fn recorded_arch(backend: &Backend, g: &Generated) -> Option<String> {
    if backend.gpu().is_none() {
        return runner_arch(backend);
    }
    match &g.gpu_blockers {
        None => None,
        Some(b) if b.is_empty() => runner_arch(backend),
        Some(_) => runner_arch(&Backend::Cpu),
    }
}

/// The cache entry for a model's runner on `arch`, keyed on the model's digest
fn model_key(arch: &str, digest: &str) -> String {
    cache::hash_parts([
        runtime::hash().as_bytes(),
        arch.as_bytes(),
        runner::MODEL_NAME.as_bytes(),
        digest.as_bytes(),
    ])[..20]
        .to_string()
}

pub(crate) fn note_to(report: &mut Draft, opts: &CheckOptions, n: String) {
    if opts.progress {
        eprintln!("warpspec: note: {n}");
    }
    report.notes.push(n);
}

/// Records the backend, and its device or thread count, in the report
pub(crate) fn describe(report: &mut Draft, opts: &CheckOptions, backend: &Backend) {
    report.backend = Some(backend.name());
    report.threads = None;
    report.device = None;
    match backend {
        Backend::Cpu if opts.dfid.is_some() => report.threads = Some(1),
        Backend::Cpu => report.threads = Some(opts.threads.count()),
        Backend::Gpu(tc) => report.device = Some(format!("{} ({})", tc.device, tc.arch)),
        #[cfg(all(feature = "metal", target_os = "macos"))]
        Backend::Metal(dev) => report.device = Some(format!("{dev} (Metal)")),
    }
}

/// How to run the runner for `opts`, on the GPU driver when `gpu`
pub fn run_plan(opts: &CheckOptions, gpu: bool) -> RunPlan {
    let search = match (opts.simulate, opts.dfid) {
        (Some(sim), _) => Search::Simulate(sim),
        (None, Some(depth)) => Search::Dfid(depth),
        (None, None) => Search::Bfs(runner::Bfs {
            slots: opts.slots,
            compact: opts.compact,
            frontier: opts.frontier,
            spill: opts.spill.clone(),
            checkpoint: opts.checkpoint.clone(),
            gpu,
            trace_limit: opts.trace_limit,
            continue_search: opts.continue_search,
        }),
    };
    RunPlan {
        threads: opts.threads.count(),
        skip_liveness: opts.generator.skip_liveness,
        no_deadlock: opts.no_deadlock,
        no_trace: opts.no_trace,
        search,
    }
}

/// `warpspec gen`: the generator alone, with the bundled modules on its search path
pub fn gen_only(
    spec: &Path,
    cfg: &Path,
    out: &Path,
    flags: &GenFlags,
    cache_dir: Option<&Path>,
) -> Result<(), Verdict> {
    let inputs = Inputs::resolve(spec, Some(cfg))?;
    let gen_bin = generator::locate()?;
    let cache =
        Cache::locate(cache_dir).map_err(|e| Stop::new(StopKind::Usage, format!("{e:#}")))?;
    let tree = runtime::shared(&cache).map_err(|e| Stop::new(StopKind::Build, format!("{e:#}")))?;
    let out = std::path::absolute(out)
        .map_err(|e| Stop::new(StopKind::Usage, format!("{}: {e}", out.display())))?;
    let g = generator::generate(
        &gen_bin,
        &inputs.spec,
        &inputs.cfg,
        &out,
        None,
        None,
        flags,
        &tree.modules_dir(),
    )?;
    eprintln!(
        "{}: {}",
        out.display(),
        g.summary.as_deref().unwrap_or("written")
    );
    for n in &g.notes {
        eprintln!("note: {n}");
    }
    Ok(())
}

/// Consent to download NVRTC: `--install-nvrtc` or `WARPSPEC_INSTALL_NVRTC` (`env`) grant
/// it, and only a run with progress on a terminal asks; `--json` turns progress off, so a JSON
/// check never prompts, even at a terminal
pub fn nvrtc_consent(
    opts: &CheckOptions,
    env: Option<&str>,
    interactive: bool,
) -> cc_toolchain::Consent {
    nvrtc_install::consent(opts.install_nvrtc, env, opts.progress && interactive)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recorded(gpu_blockers: Option<Vec<Blocker>>) -> Generated {
        Generated {
            digest: "d".into(),
            notes: Vec::new(),
            unchecked_assumptions: Vec::new(),
            summary: None,
            gpu_blockers,
            seconds: 0.0,
        }
    }

    /// A recorded generation stands in for a cuda-oxide check's generator run only when that run
    /// wrote the GPU blockers, and its model is cached where the check will look for it
    #[test]
    fn a_recorded_generation_serves_a_gpu_check_only_with_its_blockers() {
        let cuda = Backend::Gpu(crate::backend::GpuToolchain {
            device: "test".into(),
            arch: "sm_120".into(),
            build: crate::backend::CudaBuild::Oxide(crate::backend::Oxide {
                cargo_home: None,
                llc: PathBuf::new(),
                cuda_home: PathBuf::new(),
            }),
        });
        let blocker = Blocker::new(Kind::Mode, "a mode the GPU lacks", "drop it");

        assert_eq!(
            recorded_arch(&Backend::Cpu, &recorded(None)).as_deref(),
            Some("cpu")
        );
        assert_eq!(recorded_arch(&cuda, &recorded(None)), None);
        assert_eq!(
            recorded_arch(&cuda, &recorded(Some(Vec::new()))).as_deref(),
            Some("gpu-sm_120")
        );
        assert_eq!(
            recorded_arch(&cuda, &recorded(Some(vec![blocker]))).as_deref(),
            Some("cpu")
        );
    }
}

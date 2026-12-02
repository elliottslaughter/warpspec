//! `warpspec check`: generate, compile (cached) and run, collecting everything into a report

use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::backend::{Backend, BackendChoice};
use crate::cache::{self, Cache};
use crate::generator::{self, GenFlags};
use crate::outcome::{Stop, StopKind, Verdict, parse_runner};
use crate::report::{CacheInfo, Draft, Report};
use crate::runner::{self, BuildPlan, RunPlan};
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

pub struct CheckOptions {
    pub spec: PathBuf,
    pub cfg: Option<PathBuf>,
    pub backend: BackendChoice,
    pub threads: Threads,
    pub slots: Option<u64>,
    pub compact: Option<u64>,
    /// GPU frontier buffer capacity in states; the runner's default when `None`
    pub frontier: Option<u64>,
    /// `--spill`, which needs `compact`
    pub spill: Option<runner::Spill>,
    pub generator: GenFlags,
    pub no_trace: bool,
    pub trace_limit: Option<u64>,
    pub cache_dir: Option<PathBuf>,
    pub no_cache: bool,
    /// Compile and cache the runner without running it
    pub build_only: bool,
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
    let verdict = run_into(&opts, &mut draft).unwrap_or_else(Verdict::Stopped);
    draft.timings.total_s = start.elapsed().as_secs_f64();
    Report { draft, verdict }
}

fn run_into(opts: &CheckOptions, report: &mut Draft) -> Result<Verdict, Stop> {
    let usage = |m: String| Stop::new(StopKind::Usage, m);
    let inputs = Inputs::resolve(&opts.spec, opts.cfg.as_deref())?;
    report.spec = Some(inputs.spec.clone());
    report.cfg = Some(inputs.cfg.clone());
    if let Some(dir) = opts.generator.libs.iter().find(|d| !d.is_dir()) {
        return Err(usage(format!("--lib {} is not a directory", dir.display())));
    }
    let gen_bin = generator::locate()?;
    let cache = Cache::locate(opts.cache_dir.as_deref()).map_err(|e| usage(format!("{e:#}")))?;
    let tree = runtime::shared(&cache).map_err(|e| Stop::new(StopKind::Build, format!("{e:#}")))?;

    let (backend, note) = Backend::resolve(opts.backend)?;
    if let Some(n) = note {
        if opts.progress {
            eprintln!("warpspec: note: {n}");
        }
        report.notes.push(n);
    }
    if matches!(backend, Backend::Cpu) && opts.frontier.is_some() {
        // only the auto choice gets here: clap refuses --frontier with --cpu
        let n = "--frontier sizes the GPU frontier; the CPU run ignores it".to_string();
        if opts.progress {
            eprintln!("warpspec: note: {n}");
        }
        report.notes.push(n);
    }
    report.backend = Some(backend.name());
    match &backend {
        Backend::Cpu => report.threads = Some(opts.threads.count()),
        Backend::Gpu(tc) => report.device = Some(format!("{} ({})", tc.device, tc.arch)),
    }

    // generate into scratch space, then key the cache on what came out: the generator takes
    // milliseconds, and its output covers every module and flag it read
    let scratch = cache.scratch("gen").map_err(|e| usage(format!("{e:#}")))?;
    let out = scratch.path().join("model.rs");
    let generated = generator::generate(
        &gen_bin,
        &inputs.spec,
        &inputs.cfg,
        &out,
        &opts.generator,
        &tree.modules_dir(),
    );
    let generated = match generated {
        Ok(g) => g,
        Err(verdict) => return Ok(verdict),
    };
    report.timings.generate_s = generated.seconds;
    report.model_summary = generated.summary.clone();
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

    let arch = match &backend {
        Backend::Cpu => "cpu".to_string(),
        Backend::Gpu(tc) => format!("gpu-{}", tc.arch),
    };
    let key = cache::hash_parts([
        runtime::hash().as_bytes(),
        arch.as_bytes(),
        runner::MODEL_NAME.as_bytes(),
        generated.source.as_bytes(),
    ])[..20]
        .to_string();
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
            cache::copy_atomic(&out, &stored)
                .map_err(|e| Stop::new(StopKind::Build, format!("{e:#}")))?;
        }
        let _ = std::fs::write(
            model_dir.join("source.txt"),
            format!("{}\n{}\n", inputs.spec.display(), inputs.cfg.display()),
        );
    }

    let gpu = match &backend {
        Backend::Gpu(tc) => Some(tc),
        Backend::Cpu => None,
    };
    let built = runner::ensure(&BuildPlan {
        cache: &cache,
        tree: &tree,
        model_dir: &model_dir,
        gpu,
        progress: opts.progress,
    });
    let built = built?;
    report.cache = Some(CacheInfo {
        key: key.clone(),
        hit: built.cached,
        dir: (!opts.no_cache).then(|| model_dir.clone()),
    });
    report.timings.build_s = built.build_seconds;

    if opts.build_only {
        return Ok(Verdict::Built);
    }

    let plan = run_plan(opts, gpu.is_some());
    let output = runner::run(&built.path, &plan)?;
    report.timings.run_s = output.seconds;
    let parsed = parse_runner(output.success, &output.stdout, &output.stderr);
    if let Some(search) = parsed.verdict.stats().and_then(|s| s.search.as_ref()) {
        report.timings.search_s = search.seconds;
    }
    report.runner_log = parsed.log;
    report.runner = parsed.raw;
    report.trace = parsed.trace;
    report.lasso_trace = parsed.lasso_trace;
    report.trace_text = parsed.trace_text;
    Ok(parsed.verdict)
}

/// How to run the runner for `opts`, on the GPU driver when `gpu`
pub fn run_plan(opts: &CheckOptions, gpu: bool) -> RunPlan {
    RunPlan {
        threads: opts.threads.count(),
        slots: opts.slots,
        compact: opts.compact,
        frontier: opts.frontier,
        spill: opts.spill.clone(),
        gpu,
        skip_liveness: opts.generator.skip_liveness,
        no_trace: opts.no_trace,
        trace_limit: opts.trace_limit,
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

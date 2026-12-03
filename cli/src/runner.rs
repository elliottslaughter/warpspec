//! Compiling a generated model into a runner, the host driver (host/) built with its
//! `sweep` feature, which reads the model list from `TLA_SWEEP_MODELS`, and running it

use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use crate::backend::GpuToolchain;
use crate::cache::{self, Cache};
use crate::gpu_build;
use crate::outcome::{Stop, StopKind};
use crate::runtime::{self, Tree};

/// The model's name inside the runner: its module, and the prefix of its GPU kernels
pub const MODEL_NAME: &str = "user_spec";

/// The Rust flags cargo hands rustc for a build started from this environment, in cargo's
/// order of precedence
#[derive(Debug, Clone, PartialEq, Eq)]
enum RustFlags {
    /// `CARGO_ENCODED_RUSTFLAGS`, which wins whenever it is set, even empty
    Encoded(String),
    /// `RUSTFLAGS`, which wins over cargo's config whenever it is set, even empty
    Plain(String),
    /// Neither variable, so cargo's config files decide
    Config,
}

impl RustFlags {
    fn from_env() -> Self {
        let var = |n| std::env::var_os(n).map(|v| v.to_string_lossy().into_owned());
        Self::from_vars(var("CARGO_ENCODED_RUSTFLAGS"), var("RUSTFLAGS"))
    }

    fn from_vars(encoded: Option<String>, plain: Option<String>) -> Self {
        match (encoded, plain) {
            (Some(f), _) => Self::Encoded(f),
            (None, Some(f)) => Self::Plain(f),
            (None, None) => Self::Config,
        }
    }

    /// Bytes that tell every variant and value apart
    fn key(&self) -> String {
        match self {
            Self::Encoded(f) => format!("encoded\0{f}"),
            Self::Plain(f) => format!("plain\0{f}"),
            Self::Config => "config".into(),
        }
    }
}

/// The cache key of the runner built for `source` on `arch`: everything that changes the
/// binary, Rust flags included, since `--cfg warpspec_gpu_pruned_checks` in them turns the
/// GPU's checks of pruned states on
pub fn cache_key(arch: &str, source: &str) -> String {
    key_of(arch, source, &RustFlags::from_env())
}

fn key_of(arch: &str, source: &str, flags: &RustFlags) -> String {
    cache::hash_parts([
        runtime::hash().as_bytes(),
        arch.as_bytes(),
        MODEL_NAME.as_bytes(),
        source.as_bytes(),
        flags.key().as_bytes(),
    ])[..20]
        .to_string()
}

/// A runner ready to run, and whether the cache already held it
#[derive(Debug)]
pub struct Runner {
    pub path: PathBuf,
    pub cached: bool,
    /// Time spent compiling (and, on the GPU, building PTX); zero on a cache hit
    pub build_seconds: f64,
}

/// What a runner build needs
pub struct BuildPlan<'a> {
    pub cache: &'a Cache,
    pub tree: &'a Tree,
    /// Where model.rs sits and the runner goes
    pub model_dir: &'a Path,
    pub gpu: Option<&'a GpuToolchain>,
    pub progress: bool,
}

/// The runner in `model_dir`, compiled unless it is there already
pub fn ensure(plan: &BuildPlan) -> Result<Runner, Stop> {
    let bin = plan
        .model_dir
        .join(format!("runner{}", std::env::consts::EXE_SUFFIX));
    if bin.is_file() {
        return Ok(Runner {
            path: bin,
            cached: true,
            build_seconds: 0.0,
        });
    }

    let io =
        |what: &str, e: color_eyre::Report| Stop::new(StopKind::Build, format!("{what}: {e:#}"));
    let _lock = plan
        .cache
        .build_lock(|| {
            if plan.progress {
                eprintln!("warpspec: waiting for another warpspec build to finish");
            }
        })
        .map_err(|e| io("build lock", e))?;
    // another process may have built it while this one waited
    if bin.is_file() {
        return Ok(Runner {
            path: bin,
            cached: true,
            build_seconds: 0.0,
        });
    }

    let start = Instant::now();
    let model = plan.model_dir.join("model.rs");
    let (tree, features) = match plan.gpu {
        None => (plan.tree.clone(), "sweep"),
        Some(tc) => (gpu_build::tree(plan, tc, &model)?, "gpu,sweep"),
    };

    let list = plan.model_dir.join("models.rs");
    let model_lit = model.to_str().ok_or_else(|| {
        Stop::new(
            StopKind::Build,
            format!("cache path {} is not UTF-8", model.display()),
        )
    })?;
    std::fs::write(
        &list,
        format!(
            "// written by warpspec check\nmodels! {{\n    {MODEL_NAME} => {model_lit:?},\n}}\n"
        ),
    )
    .map_err(|e| io("write models.rs", e.into()))?;

    if plan.progress {
        eprintln!(
            "warpspec: compiling the model runner ({} build)",
            if plan.gpu.is_some() { "GPU" } else { "CPU" }
        );
    }
    let target = plan.cache.target_dir();
    let mut cmd = cargo();
    cmd.args([
        "build",
        "--release",
        "--locked",
        "--features",
        features,
        // diagnostics still go to stderr, and stdout names the binary cargo built
        "--message-format",
        "json-render-diagnostics",
    ])
    .current_dir(tree.host_dir())
    .env("CARGO_TARGET_DIR", &target)
    // keep intermediate artifacts in the cache too, whatever build-dir cargo's config names
    .env("CARGO_BUILD_BUILD_DIR", &target)
    .env("CARGO_PROFILE_RELEASE_DEBUG", "0")
    // deeply nested generated successor code overflows rustc's default stack
    .env("RUST_MIN_STACK", (256u64 << 20).to_string())
    .env("TLA_SWEEP_MODELS", &list);
    let stdout = run_build(cmd, "compiling the runner")?;

    // a cargo config's build.target moves the binary under target/<triple>/, so the path
    // comes from cargo rather than from the target directory's usual layout
    let built = built_executable(&stdout, "tla-gpu-host").ok_or_else(|| {
        Stop::new(
            StopKind::Build,
            "cargo reported no tla-gpu-host executable for the runner",
        )
    })?;
    cache::copy_atomic(&built, &bin).map_err(|e| io("store the runner", e))?;
    Ok(Runner {
        path: bin,
        cached: false,
        build_seconds: start.elapsed().as_secs_f64(),
    })
}

/// `cargo` without the variables that would move the nested build's output away from
/// `target/release`, such as an enclosing `cargo run`'s target directory
fn cargo() -> Command {
    let mut cmd = Command::new("cargo");
    for var in [
        "CARGO_TARGET_DIR",
        "CARGO_BUILD_TARGET_DIR",
        "CARGO_BUILD_TARGET",
    ] {
        cmd.env_remove(var);
    }
    cmd
}

/// The executable cargo's JSON messages report for the binary target `name`
fn built_executable(messages: &str, name: &str) -> Option<PathBuf> {
    messages
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|m| m["reason"] == "compiler-artifact" && m["target"]["name"] == name)
        .filter_map(|m| m["executable"].as_str().map(PathBuf::from))
        .next_back()
}

/// Runs a build, returning its stdout, or its error lines on failure
pub(crate) fn run_build(mut cmd: Command, what: &str) -> Result<String, Stop> {
    let out = cmd
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Stop::new(StopKind::Build, format!("{what}: run cargo: {e}")))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }

    let text = crate::outcome::strip_ansi(&String::from_utf8_lossy(&out.stderr));
    let errors: Vec<&str> = text
        .lines()
        .filter(|l| l.contains("error"))
        .take(8)
        .collect();
    let detail = if errors.is_empty() {
        text.lines()
            .rev()
            .take(8)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        errors.join("\n")
    };
    Err(Stop::new(
        StopKind::Build,
        format!("{what} failed:\n{detail}"),
    ))
}

/// `--spill DIR [--spill-ram BYTES]`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spill {
    pub dir: PathBuf,
    /// Host memory it may fill before writing files; the runner's default without one
    pub ram: Option<u64>,
}

/// How to run a runner
pub struct RunPlan {
    pub threads: usize,
    pub slots: Option<u64>,
    pub compact: Option<u64>,
    /// GPU frontier buffer capacity in states; the CPU driver has no frontier buffers
    pub frontier: Option<u64>,
    pub spill: Option<Spill>,
    pub gpu: bool,
    pub skip_liveness: bool,
    /// Run the depth-first driver to behaviors of this many states instead of the BFS, which
    /// takes none of the BFS's sizes
    pub dfid: Option<NonZeroU32>,
    pub no_trace: bool,
    pub trace_limit: Option<u64>,
    /// `--continue`, which only the CPU driver takes
    pub continue_search: bool,
}

/// The runner's exit status, stdout and stderr
pub struct RunOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    pub seconds: f64,
}

pub fn run(runner: &Path, plan: &RunPlan) -> Result<RunOutput, Stop> {
    let mut cmd = command(runner, plan);
    let start = Instant::now();
    let out = cmd
        .output()
        .map_err(|e| Stop::new(StopKind::Runner, format!("run {}: {e}", runner.display())))?;
    Ok(RunOutput {
        success: out.status.success(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        seconds: start.elapsed().as_secs_f64(),
    })
}

/// The runner's command line for `plan`
pub fn command(runner: &Path, plan: &RunPlan) -> Command {
    let mut cmd = Command::new(runner);
    match plan.dfid {
        Some(depth) => {
            cmd.args([
                "gen-cpu-dfid",
                "--model",
                MODEL_NAME,
                "--max-depth",
                &depth.to_string(),
            ]);
        }
        None => bfs_args(&mut cmd, plan),
    }
    if plan.skip_liveness {
        cmd.arg("--skip-liveness");
    }
    if plan.no_trace {
        cmd.arg("--no-trace");
    }
    cmd.env("RUST_BACKTRACE", "0")
        .env_remove("TLAGPU_PTX")
        .env("RUST_LIB_BACKTRACE", "0")
        .stdin(Stdio::null());
    cmd
}

/// The BFS driver's subcommand and sizes
fn bfs_args(cmd: &mut Command, plan: &RunPlan) {
    if plan.gpu {
        cmd.args(["gen-gpu-bfs", "--model", MODEL_NAME]);
    } else {
        cmd.args([
            "gen-cpu-bfs",
            "--model",
            MODEL_NAME,
            "--threads",
            &plan.threads.to_string(),
        ]);
    }
    if let Some(s) = plan.slots {
        cmd.arg("--slots").arg(s.to_string());
    }
    if let Some(c) = plan.compact {
        cmd.arg("--compact").arg(c.to_string());
    }
    if let (true, Some(f)) = (plan.gpu, plan.frontier) {
        cmd.arg("--frontier").arg(f.to_string());
    }
    if let Some(s) = &plan.spill {
        cmd.arg("--spill").arg(&s.dir);
        if let Some(r) = s.ram {
            cmd.arg("--spill-ram").arg(r.to_string());
        }
    }
    if let Some(limit) = plan.trace_limit {
        cmd.arg("--trace-limit").arg(limit.to_string());
    }
    if plan.continue_search {
        cmd.arg("--continue");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_flags_select_their_own_runner() {
        use RustFlags::{Config, Encoded, Plain};
        let cfg = "--cfg warpspec_gpu_pruned_checks";
        let key = |f: RustFlags| key_of("gpu-sm_120", "model", &f);
        let keys = [
            key(Config),
            key(Plain(String::new())),
            key(Plain(cfg.into())),
            // cargo ignores RUSTFLAGS once CARGO_ENCODED_RUSTFLAGS is set, even empty
            key(Encoded(String::new())),
            key(Encoded("--cfg\x1fwarpspec_gpu_pruned_checks".into())),
        ];
        for (i, a) in keys.iter().enumerate() {
            assert_eq!(a.len(), 20);
            for b in &keys[i + 1..] {
                assert_ne!(a, b);
            }
        }
        assert_eq!(keys[2], key(Plain(cfg.into())));
        assert_eq!(
            RustFlags::from_vars(Some(String::new()), Some(cfg.into())),
            Encoded(String::new())
        );
        assert_eq!(
            RustFlags::from_vars(None, Some(cfg.into())),
            Plain(cfg.into())
        );
        assert_eq!(RustFlags::from_vars(None, None), Config);
        assert_ne!(keys[0], key_of("cpu", "model", &Config));
    }

    #[test]
    fn executable_comes_from_cargo_messages() {
        let messages = concat!(
            r#"{"reason":"compiler-artifact","target":{"name":"serde"},"executable":null}"#,
            "\n",
            r#"{"reason":"compiler-artifact","target":{"name":"tla-gpu-host"},"executable":"/t/x86_64-unknown-linux-gnu/release/tla-gpu-host"}"#,
            "\n",
            r#"{"reason":"build-finished","success":true}"#,
        );
        assert_eq!(
            built_executable(messages, "tla-gpu-host"),
            Some(PathBuf::from(
                "/t/x86_64-unknown-linux-gnu/release/tla-gpu-host"
            ))
        );
        assert_eq!(built_executable(messages, "other"), None);
    }

    #[test]
    fn frontier_reaches_only_the_gpu_driver_and_spill_both() {
        let args = |gpu| {
            let plan = RunPlan {
                threads: 4,
                slots: None,
                compact: Some(64),
                frontier: Some(1 << 20),
                spill: Some(Spill {
                    dir: "/s".into(),
                    ram: Some(4096),
                }),
                gpu,
                skip_liveness: true,
                dfid: None,
                no_trace: false,
                trace_limit: None,
                continue_search: false,
            };
            command(Path::new("/r"), &plan)
                .get_args()
                .map(|a| a.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(
            args(true),
            "gen-gpu-bfs --model user_spec --compact 64 --frontier 1048576 --spill /s --spill-ram 4096 --skip-liveness"
        );
        assert_eq!(
            args(false),
            "gen-cpu-bfs --model user_spec --threads 4 --compact 64 --spill /s --spill-ram 4096 --skip-liveness"
        );
    }

    #[test]
    fn dfid_runs_the_depth_first_driver_without_the_bfs_sizes() {
        let plan = RunPlan {
            threads: 8,
            slots: Some(1 << 20),
            compact: None,
            frontier: None,
            spill: None,
            gpu: false,
            skip_liveness: true,
            dfid: NonZeroU32::new(5),
            no_trace: true,
            trace_limit: Some(100),
            continue_search: false,
        };
        let args: Vec<String> = command(Path::new("/r"), &plan)
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args.join(" "),
            "gen-cpu-dfid --model user_spec --max-depth 5 --skip-liveness --no-trace"
        );
    }
}

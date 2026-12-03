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
use crate::runtime::SharedTree;

/// The model's name inside the runner: its module, and the prefix of its GPU kernels
pub const MODEL_NAME: &str = "user_spec";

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
    pub tree: &'a SharedTree,
    /// Where model.rs sits and the runner goes
    pub model_dir: &'a Path,
    pub gpu: Option<&'a GpuToolchain>,
    pub progress: bool,
}

/// Why a runner did not build
#[derive(Debug)]
pub enum BuildError {
    /// cuda-oxide could not compile the model's kernels, which the CPU runner does without
    Kernels(Stop),
    /// No `cargo` on PATH to compile the runner with
    NoCargo,
    Other(Stop),
}

impl From<Stop> for BuildError {
    fn from(s: Stop) -> Self {
        Self::Other(s)
    }
}

/// The runner in `model_dir`, compiled unless it is there already
pub fn ensure(plan: &BuildPlan) -> Result<Runner, BuildError> {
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

    if crate::cc_toolchain::Env::from_process()
        .which("cargo")
        .is_none()
    {
        return Err(BuildError::NoCargo);
    }
    let start = Instant::now();
    let model = plan.model_dir.join("model.rs");
    let (host_dir, features) = match plan.gpu {
        None => (plan.tree.host_dir(), "sweep,lean"),
        Some(tc) => (gpu_build::tree(plan, tc, &model)?.host_dir(), "gpu,sweep"),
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
    let target = plan.cache.target_dir(crate::runtime::hash());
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
    .current_dir(host_dir)
    .env("CARGO_TARGET_DIR", &target)
    // keep intermediate artifacts in the cache too, whatever build-dir cargo's config names
    .env("CARGO_BUILD_BUILD_DIR", &target)
    .env("CARGO_PROFILE_RELEASE_DEBUG", "0")
    // deeply nested generated successor code overflows rustc's default stack
    .env("RUST_MIN_STACK", (256u64 << 20).to_string())
    .env("TLA_SWEEP_MODELS", &list);
    if plan.gpu.is_none() {
        // every CPU runner is the same host library and binary with another model, so
        // incremental compilation reuses what the last one compiled outside the model
        cmd.env("CARGO_PROFILE_RELEASE_INCREMENTAL", "true");
    }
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
pub(crate) fn cargo() -> Command {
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
pub(crate) fn built_executable(messages: &str, name: &str) -> Option<PathBuf> {
    messages
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|m| m["reason"] == "compiler-artifact" && m["target"]["name"] == name)
        .filter_map(|m| m["executable"].as_str().map(PathBuf::from))
        .next_back()
}

/// Runs a build, returning its stdout, or its error lines on failure
pub(crate) fn run_build(mut cmd: Command, what: &str) -> Result<String, Stop> {
    let out = crate::proc::output(cmd.stdin(Stdio::null()))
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

/// `--checkpoint`, `--checkpoint-interval` and `--recover`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    pub dir: Option<PathBuf>,
    pub interval: Option<u64>,
    pub recover: Option<PathBuf>,
}

/// How to run a runner
pub struct RunPlan {
    pub threads: usize,
    pub skip_liveness: bool,
    /// Report no deadlock whatever the cfg says, a runner flag that keeps the cache key
    pub no_deadlock: bool,
    pub no_trace: bool,
    pub search: Search,
}

/// What the runner does: search every reachable state breadth first, search behaviors up to
/// a number of states depth first, or walk random behaviors
pub enum Search {
    Bfs(Bfs),
    /// `--dfid`: behaviors of at most this many states, on one thread with none of the BFS's
    /// sizes
    Dfid(NonZeroU32),
    Simulate(Simulate),
}

/// A breadth-first search's sizing, on the CPU or the GPU driver
pub struct Bfs {
    pub slots: Option<u64>,
    pub compact: Option<u64>,
    /// GPU frontier buffer capacity in states; the CPU driver has no frontier buffers
    pub frontier: Option<u64>,
    pub spill: Option<Spill>,
    /// Checkpointing, for the CPU driver only
    pub checkpoint: Option<Checkpoint>,
    pub gpu: bool,
    pub trace_limit: Option<u64>,
    /// `--continue`, which only the CPU driver takes
    pub continue_search: bool,
}

/// `--simulate`: how many random behaviors to walk, how far, and the seed they derive from
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Simulate {
    pub traces: u64,
    /// The most steps a behavior takes after its initial state
    pub depth: u64,
    pub seed: u64,
}

impl Simulate {
    pub const DEFAULT_TRACES: u64 = 10_000;
    /// TLC's default `-depth`
    pub const DEFAULT_DEPTH: u64 = 100;
}

/// The runner's exit status, stdout and stderr
pub struct RunOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    pub seconds: f64,
}

pub fn run(exe: &Exe, plan: &RunPlan) -> Result<RunOutput, Stop> {
    let mut cmd = command_for(exe, plan);
    let runner = exe.parts().0;
    let start = Instant::now();
    let failed =
        |e: std::io::Error| Stop::new(StopKind::Runner, format!("run {}: {e}", runner.display()));
    let checkpointing = matches!(
        &plan.search,
        Search::Bfs(Bfs {
            checkpoint: Some(_),
            ..
        })
    );
    let out = if checkpointing {
        // a checkpointing runner pauses on Ctrl-C or SIGTERM and reports it, so this process
        // stays to print that report; the handlers go in before the spawn so that no signal
        // can end this process and leave the runner searching on its own
        let pause = crate::pause::hold();
        crate::pause::own_group(&mut cmd);
        let child = cmd
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(failed)?;
        pause.forward_to(child.id());
        // SIGHUP and SIGQUIT, which the runner does not pause on, kill its group as they
        // kill every other child's, and Ctrl-Z stops it with this process
        let _registered = crate::proc::Registered::new(child.id());
        child.wait_with_output().map_err(failed)?
    } else {
        crate::proc::output(&mut cmd).map_err(failed)?
    };
    Ok(RunOutput {
        success: out.status.success(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        seconds: start.elapsed().as_secs_f64(),
    })
}

/// What runs a check: a runner rustc built with the model compiled in, or `warpspec` itself
/// running the host drivers over a model compiled without rustc (`zero_rustc`)
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Exe {
    Built(PathBuf),
    Zero { warpspec: PathBuf, model: ZeroModel },
}

/// A model `warpspec __runner` runs
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ZeroModel {
    /// Compiled by Cranelift in the runner process from the generated model, described by
    /// the generator's description of its C lowering
    Jit {
        model: PathBuf,
        description: PathBuf,
    },
    /// A model library a C compiler built from the generated model, which a checkpoint names
    /// as the JIT and a runner rustc built do
    Library { model: PathBuf, library: PathBuf },
}

impl Exe {
    /// The program, the arguments before the driver's command, and the driver's flags that
    /// name the model
    fn parts(&self) -> (&Path, Vec<std::ffi::OsString>, Vec<std::ffi::OsString>) {
        match self {
            Exe::Built(p) => (p, Vec::new(), vec!["--model".into(), MODEL_NAME.into()]),
            Exe::Zero { warpspec, model } => {
                let (rs, flag, lowering) = match model {
                    ZeroModel::Jit { model, description } => (model, "--description", description),
                    ZeroModel::Library { model, library } => (model, "--library", library),
                };
                let lead = vec![
                    "__runner".into(),
                    "--model".into(),
                    rs.clone().into_os_string(),
                    flag.into(),
                    lowering.clone().into_os_string(),
                    "--".into(),
                ];
                (warpspec, lead, vec!["--installed".into()])
            }
        }
    }
}

/// The command line that runs `plan` on `exe`
pub fn command_for(exe: &Exe, plan: &RunPlan) -> Command {
    let (program, lead, model) = exe.parts();
    let mut cmd = Command::new(program);
    cmd.args(lead);
    let threads = plan.threads.to_string();
    match &plan.search {
        Search::Simulate(sim) => {
            cmd.arg("gen-cpu-simulate")
                .args(&model)
                .args(["--threads", &threads]);
            cmd.arg("--num-traces").arg(sim.traces.to_string());
            cmd.arg("--depth").arg(sim.depth.to_string());
            cmd.arg("--seed").arg(sim.seed.to_string());
        }
        Search::Dfid(depth) => {
            cmd.arg("gen-cpu-dfid")
                .args(&model)
                .args(["--max-depth", &depth.to_string()]);
        }
        Search::Bfs(bfs) => {
            if bfs.gpu {
                cmd.arg("gen-gpu-bfs").args(&model);
            } else {
                cmd.arg("gen-cpu-bfs")
                    .args(&model)
                    .args(["--threads", &threads]);
            }
            if let Some(s) = bfs.slots {
                cmd.arg("--slots").arg(s.to_string());
            }
            if let Some(c) = bfs.compact {
                cmd.arg("--compact").arg(c.to_string());
            }
            if let (true, Some(f)) = (bfs.gpu, bfs.frontier) {
                cmd.arg("--frontier").arg(f.to_string());
            }
            if let Some(s) = &bfs.spill {
                cmd.arg("--spill").arg(&s.dir);
                if let Some(r) = s.ram {
                    cmd.arg("--spill-ram").arg(r.to_string());
                }
            }
            if let (false, Some(c)) = (bfs.gpu, &bfs.checkpoint) {
                if let Some(d) = &c.dir {
                    cmd.arg("--checkpoint").arg(d);
                }
                if let Some(s) = c.interval {
                    cmd.arg("--checkpoint-interval").arg(s.to_string());
                }
                if let Some(d) = &c.recover {
                    cmd.arg("--recover").arg(d);
                }
            }
            if let Some(limit) = bfs.trace_limit {
                cmd.arg("--trace-limit").arg(limit.to_string());
            }
            if bfs.continue_search {
                cmd.arg("--continue");
            }
        }
    }
    if plan.skip_liveness {
        cmd.arg("--skip-liveness");
    }
    if plan.no_deadlock {
        cmd.arg("--no-deadlock");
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

#[cfg(test)]
mod tests {
    use super::*;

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
                skip_liveness: true,
                no_deadlock: true,
                no_trace: false,
                search: Search::Bfs(Bfs {
                    slots: None,
                    compact: Some(64),
                    frontier: Some(1 << 20),
                    spill: Some(Spill {
                        dir: "/s".into(),
                        ram: Some(4096),
                    }),
                    checkpoint: Some(Checkpoint {
                        dir: Some("/c".into()),
                        interval: Some(0),
                        recover: Some("/c".into()),
                    }),
                    gpu,
                    trace_limit: None,
                    continue_search: false,
                }),
            };
            command_for(&Exe::Built("/r".into()), &plan)
                .get_args()
                .map(|a| a.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(
            args(true),
            "gen-gpu-bfs --model user_spec --compact 64 --frontier 1048576 --spill /s --spill-ram 4096 --skip-liveness --no-deadlock"
        );
        assert_eq!(
            args(false),
            "gen-cpu-bfs --model user_spec --threads 4 --compact 64 --spill /s --spill-ram 4096 --checkpoint /c --checkpoint-interval 0 --recover /c --skip-liveness --no-deadlock"
        );
    }

    #[test]
    fn dfid_runs_the_depth_first_driver_without_the_bfs_sizes() {
        let plan = RunPlan {
            threads: 8,
            skip_liveness: true,
            no_deadlock: true,
            no_trace: true,
            search: Search::Dfid(NonZeroU32::new(5).expect("5 is not 0")),
        };
        let args: Vec<String> = command_for(&Exe::Built("/r".into()), &plan)
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args.join(" "),
            "gen-cpu-dfid --model user_spec --max-depth 5 --skip-liveness --no-deadlock --no-trace"
        );
    }

    #[test]
    fn simulation_runs_the_cpu_simulator_with_its_seed() {
        let plan = RunPlan {
            threads: 3,
            skip_liveness: false,
            no_deadlock: false,
            no_trace: true,
            search: Search::Simulate(Simulate {
                traces: 500,
                depth: 40,
                seed: 9,
            }),
        };
        let args: Vec<String> = command_for(&Exe::Built("/r".into()), &plan)
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args.join(" "),
            "gen-cpu-simulate --model user_spec --threads 3 --num-traces 500 --depth 40 --seed 9 --no-trace"
        );
    }
}

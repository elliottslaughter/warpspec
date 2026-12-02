//! `warpspec`: checks a TLA+ spec with one command. `warpspec check Spec.tla` runs the
//! generator, compiles the generated model against the host driver into a cached runner,
//! runs it on the GPU or the CPU and prints a TLC-style summary or one JSON object
//!
//! Exit codes are TLC 1.8.0's: 0 no error, 10 a false assumption, 11 deadlock, 12 invariant or
//! safety property violated, 13 temporal/liveness property violated, 76 an error evaluating an
//! invariant, 75 one computing a successor, and 1 for anything that stopped the check itself
//! (usage, an unsupported construct, a build failure, a full table)
//!
//! Built with the `remote` feature, `warpspec check --remote` checks the spec on the warpspec
//! remote GPU service instead (`remote/`), with the same report and exit codes

mod backend;
mod cache;
mod check;
mod generator;
mod outcome;
#[cfg(feature = "remote")]
mod remote;
mod report;
mod runner;
mod runtime;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};

use crate::backend::BackendChoice;
use crate::check::CheckOptions;
use crate::outcome::{Stop, StopKind};

#[derive(Parser)]
#[command(
    name = "warpspec",
    version,
    about = "Explicit-state TLA+ model checking on an NVIDIA GPU or every CPU core"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Check a spec: generate, compile (cached) and run the model checker
    Check(CheckArgs),
    /// Only generate the Rust model for a spec and cfg (what `check` compiles)
    Gen(GenArgs),
}

#[derive(Args)]
struct GeneratorFlags {
    /// Extra directory to look for EXTENDS and INSTANCE modules in, such as
    /// CommunityModules/modules (repeatable)
    #[arg(long = "lib", value_name = "DIR")]
    libs: Vec<PathBuf>,
    /// Bits for an integer whose type and constraints leave a side unbounded: 1 to 32, as
    /// TLC's integers are 32-bit
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..=32))]
    int_bits: Option<u32>,
    /// Skip liveness, action and initial-state PROPERTY checks (required for --gpu or --compact)
    #[arg(long)]
    skip_liveness: bool,
}

#[derive(Args)]
struct CheckArgs {
    /// The spec's root module
    spec: PathBuf,
    /// The TLC config; defaults to the .cfg next to the spec with the same name
    cfg: Option<PathBuf>,
    /// Run on the CPU even when a GPU is available
    #[arg(long, conflicts_with = "gpu")]
    cpu: bool,
    /// Run on GPU 0; fails with a setup hint when no GPU or cuda-oxide toolchain is found
    #[arg(long)]
    gpu: bool,
    /// CPU worker threads, or `auto` for one per core
    #[arg(long, value_name = "N|auto", default_value = "auto", value_parser = check::parse_threads)]
    threads: check::Threads,
    /// Fingerprint-table slots, 8 bytes each (a number or 2^k); with --compact, the
    /// per-level table's
    #[arg(long, value_name = "N", value_parser = check::parse_count)]
    slots: Option<u64>,
    /// Keep the visited set in a compact table of this many 64-byte buckets (a number or
    /// 2^k), about 6 bytes a state, instead of 8-byte slots
    #[arg(long, value_name = "BUCKETS", value_parser = check::parse_count)]
    compact: Option<u64>,
    /// GPU runs: capacity of each of the two frontier buffers, in states (a number or 2^k;
    /// default 2^24); with --compact it also sizes the candidate buffer
    #[arg(long, value_name = "N", value_parser = check::parse_count, conflicts_with = "cpu")]
    frontier: Option<u64>,
    /// With --compact: once the visited set or the frontier outgrows the compact set (on the
    /// GPU, device memory), keep the rest in host memory and then in files under DIR
    #[arg(long, value_name = "DIR", requires = "compact")]
    spill: Option<PathBuf>,
    /// Host memory --spill may fill before it writes to files, such as 512M or 64G
    /// [default on Linux: half the memory available when the run starts; required elsewhere]
    #[arg(long, value_name = "BYTES", requires = "spill", value_parser = check::parse_bytes)]
    spill_ram: Option<u64>,
    #[command(flatten)]
    generator: GeneratorFlags,
    /// Do not reconstruct or print a counterexample trace on violation or deadlock
    #[arg(long)]
    no_trace: bool,
    /// Maximum states the counterexample trace search may keep (a number or 2^k)
    #[arg(long, value_name = "N", value_parser = check::parse_count)]
    trace_limit: Option<u64>,
    /// Print one JSON object on stdout instead of the human-readable summary
    #[arg(long)]
    json: bool,
    /// Where generated models, compiled runners and the shared build directory live
    /// [default: $WARPSPEC_CACHE_DIR, else $XDG_CACHE_HOME/warpspec, else ~/.cache/warpspec]
    #[arg(long, value_name = "DIR")]
    cache_dir: Option<PathBuf>,
    /// Regenerate and recompile the model in a scratch directory instead of reusing or
    /// storing a cached runner (dependencies stay cached)
    #[arg(long)]
    no_cache: bool,
    /// Generate and compile the runner (and, with --gpu, its kernels) into the cache without
    /// running it, so a later check starts at once; WARPSPEC_ARCH=sm_XX builds GPU kernels on
    /// a machine without the GPU
    #[arg(long, conflicts_with = "no_cache")]
    build_only: bool,
    #[cfg(feature = "remote")]
    #[command(flatten)]
    remote: RemoteFlags,
}

/// Checking on the remote GPU service, which needs none of this machine's toolchains
#[cfg(feature = "remote")]
#[derive(Args)]
struct RemoteFlags {
    /// Check on the warpspec remote GPU service instead of this machine: safety only, no
    /// counterexample trace; sends the spec, its cfg and the modules beside it
    #[arg(
        long,
        conflicts_with_all = ["cpu", "gpu", "threads", "frontier", "spill", "libs", "trace_limit", "cache_dir", "no_cache", "build_only"]
    )]
    remote: bool,
    /// The service's address [default: $WARPSPEC_REMOTE_URL]; the key comes from
    /// $WARPSPEC_API_KEY
    #[arg(long, value_name = "URL", requires = "remote")]
    remote_url: Option<String>,
    /// The GPU the remote check runs on
    #[arg(long, value_enum, value_name = "TIER", requires = "remote")]
    gpu_tier: Option<remote::Tier>,
}

#[derive(Args)]
struct GenArgs {
    spec: PathBuf,
    cfg: PathBuf,
    out: PathBuf,
    #[command(flatten)]
    generator: GeneratorFlags,
    #[arg(long, value_name = "DIR")]
    cache_dir: Option<PathBuf>,
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => {
            // clap's own exit code for a usage error is 2, which TLC reserves for nothing; the
            // CLI's errors are 1
            let _ = e.print();
            if !e.use_stderr() {
                return ExitCode::SUCCESS;
            }
            // a script that asked for JSON gets its one object even when the flags are wrong
            if std::env::args_os().skip(1).any(|a| a == "--json") {
                let report = report::Report {
                    draft: report::Draft::new(None),
                    verdict: Stop::new(StopKind::Usage, usage_message(&e)).into(),
                };
                println!("{}", report.to_json());
            }
            return ExitCode::from(1);
        }
    };

    match cli.cmd {
        Cmd::Check(args) => {
            let json = args.json;
            #[cfg(feature = "remote")]
            if args.remote.remote {
                return finish(
                    &remote::run(remote::RemoteCheck {
                        spec: args.spec,
                        cfg: args.cfg,
                        url: args.remote.remote_url,
                        tier: args.remote.gpu_tier.unwrap_or_default(),
                        skip_liveness: args.generator.skip_liveness,
                        int_bits: args.generator.int_bits,
                        slots: args.slots,
                        compact: args.compact,
                        progress: !json,
                    }),
                    json,
                );
            }
            finish(&check::run(check_options(args)), json)
        }
        Cmd::Gen(args) => {
            let flags = generator::GenFlags {
                libs: args.generator.libs,
                int_bits: args.generator.int_bits,
                skip_liveness: args.generator.skip_liveness,
            };
            match check::gen_only(
                &args.spec,
                &args.cfg,
                &args.out,
                &flags,
                args.cache_dir.as_deref(),
            ) {
                Ok(()) => ExitCode::SUCCESS,
                Err(verdict) => {
                    eprintln!("warpspec: {}", report::describe(&verdict));
                    ExitCode::from(verdict.exit_code())
                }
            }
        }
    }
}

/// The options `warpspec check` runs with, from its arguments
fn check_options(args: CheckArgs) -> CheckOptions {
    CheckOptions {
        spec: args.spec,
        cfg: args.cfg,
        backend: BackendChoice::from_flags(args.cpu, args.gpu),
        threads: args.threads,
        slots: args.slots,
        compact: args.compact,
        frontier: args.frontier,
        spill: args.spill.map(|dir| runner::Spill {
            dir,
            ram: args.spill_ram,
        }),
        generator: generator::GenFlags {
            libs: args.generator.libs,
            int_bits: args.generator.int_bits,
            skip_liveness: args.generator.skip_liveness,
        },
        no_trace: args.no_trace,
        trace_limit: args.trace_limit,
        cache_dir: args.cache_dir,
        no_cache: args.no_cache,
        build_only: args.build_only,
        progress: !args.json,
    }
}

/// Prints a finished check and gives its exit code
fn finish(report: &report::Report, json: bool) -> ExitCode {
    if json {
        println!("{}", report.to_json());
    } else {
        report.print_human();
    }

    ExitCode::from(report.verdict.exit_code())
}

/// clap's error without its `error: ` prefix and closing `--help` advice
fn usage_message(e: &clap::Error) -> String {
    let text = e.render().to_string();
    let text = text.strip_prefix("error: ").unwrap_or(&text);
    text.split("\n\nFor more information")
        .next()
        .unwrap_or(text)
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn frontier_reaches_the_gpu_runner() {
        let cli = Cli::try_parse_from(["warpspec", "check", "S.tla", "--frontier", "2^20"])
            .expect("the arguments parse");
        let Cmd::Check(args) = cli.cmd else {
            panic!("a check")
        };
        let plan = check::run_plan(&check_options(args), true);
        let args: Vec<String> = runner::command(Path::new("/r"), &plan)
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(
            args.windows(2).any(|w| w == ["--frontier", "1048576"]),
            "{args:?}"
        );
    }
}

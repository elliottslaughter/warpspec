//! Repository automation for tla-gpu-model-checker, run as `cargo xtask <command>` from the
//! repository root

mod bench;
mod scan;
mod submit;
mod tlc;

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use color_eyre::eyre::Result;

use crate::bench::host::{ChildFailed, RepoRoot};

#[derive(Debug, Parser)]
#[command(
    name = "xtask",
    about = "Repository automation for tla-gpu-model-checker"
)]
struct Cli {
    /// Repository root the outputs and pinned tools resolve against [env: XTASK_REPO_ROOT]
    #[arg(long, global = true, hide = true)]
    repo_root: Option<std::path::PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Run, time, profile and collect oracle counts from TLC
    #[command(subcommand)]
    Tlc(tlc::TlcCommand),
    /// CPU benchmark arms: the hand-compiled and generated checkers and tla-mc
    #[command(subcommand)]
    Bench(bench::BenchCommand),
    /// Scan TLA+ specs and TLC configs for the features a new checker must support
    ScanFeatures(scan::ScanArgs),
    /// Submit CPU tasks and GPU queue jobs through homebased
    #[command(subcommand)]
    Submit(submit::SubmitCommand),
}

fn main() -> ExitCode {
    if let Err(report) = color_eyre::install() {
        eprintln!("{report:?}");
        return ExitCode::FAILURE;
    }

    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        // a failed child keeps its own exit status, as the scripts' `set -e` and `exec` did
        Err(report) => match report.downcast_ref::<ChildFailed>() {
            Some(failed) => {
                eprintln!("{failed}");
                ExitCode::from(failed.exit_code())
            }
            None => {
                eprintln!("Error: {report:?}");
                ExitCode::FAILURE
            }
        },
    }
}

fn run(cli: Cli) -> Result<()> {
    let root = RepoRoot::resolve(bench::host::flag_or_env(cli.repo_root, "XTASK_REPO_ROOT")?)?;
    match cli.command {
        Command::Tlc(command) => tlc::run(&root, command),
        Command::Bench(command) => bench::run(&root, command),
        Command::ScanFeatures(args) => scan::run(args),
        Command::Submit(command) => submit::run(&root, command),
    }
}

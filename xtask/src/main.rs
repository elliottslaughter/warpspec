use std::process::ExitCode;

use clap::Parser;
use color_eyre::eyre::Result;
use xtask::cli::{Cli, run};

fn main() -> Result<ExitCode> {
    color_eyre::install()?;
    run(Cli::parse())
}

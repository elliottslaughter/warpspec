//! Timed tla-mc runs: builds third_party/tla-mc once, then times one compiled check

use std::path::PathBuf;
use std::process::Command;

use clap::Args;
use color_eyre::eyre::Result;

use crate::bench::host::{self, LineSink, RepoRoot, RunLog, StdoutSink, Tag, WallClock, Workers};

#[derive(Debug, Args)]
pub struct TlamcArgs {
    #[command(flatten)]
    run: TlamcRun,
    /// tla-mc mode flags, split on whitespace; defaults to TLAMC_MODE, else -compile
    #[arg(long, allow_hyphen_values = true)]
    mode: Option<String>,
}

/// The positional arguments of a timed tla-mc run
#[derive(Debug, Clone, Args)]
pub struct TlamcRun {
    /// tla-mc worker count
    pub workers: Workers,
    /// Root module, relative to the repository root
    pub spec: PathBuf,
    /// Model config, relative to the spec's directory
    pub cfg: String,
    /// Run name: the log goes to results/tlamc/<tag>.log
    pub tag: Tag,
}

/// The mode flags tla-mc runs with
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mode(Vec<String>);

impl Mode {
    /// `${TLAMC_MODE--compile}`: -compile when unset, else the variable's words (none if empty)
    pub fn from_env() -> Self {
        match std::env::var("TLAMC_MODE") {
            Ok(value) => Self::from_words(&value),
            Err(_) => Self(vec!["-compile".to_owned()]),
        }
    }

    fn from_words(value: &str) -> Self {
        Self(value.split_whitespace().map(str::to_owned).collect())
    }
}

/// Runs the `bench tlamc` subcommand
pub fn command(root: &RepoRoot, args: &TlamcArgs) -> Result<()> {
    let mode = match &args.mode {
        Some(words) => Mode::from_words(words),
        None => Mode::from_env(),
    };
    run(root, &args.run, &mode, &mut StdoutSink)
}

/// Builds tla-mc if needed, then times one run, appending its output to
/// results/tlamc/<tag>.log, as scripts/tlamc_bench.sh did
pub fn run(root: &RepoRoot, run: &TlamcRun, mode: &Mode, sink: &mut dyn LineSink) -> Result<()> {
    let target = host::home()?.join(".cache/tla-gpu/target-tlamc");
    let bin = target.join("release/tla-mc");
    let source = root.join("third_party/tla-mc");
    if !host::is_executable(&bin) {
        let mut build = Command::new("cargo");
        host::clean_cargo_env(&mut build)
            .args(["build", "--release", "--locked"])
            .current_dir(&source)
            .env("CARGO_TARGET_DIR", &target);
        host::run_status("cargo build (tla-mc)", &mut build)?;
    }

    let header = format!(
        "date={} workers={} cfg={} rev={}\n{}",
        host::chicago_date("%F %T %Z")?,
        run.workers,
        run.cfg,
        git_head(&source),
        host::uptime()?
    );
    let mut log = RunLog::create(root.join(format!("results/tlamc/{}.log", run.tag)), &header)?;
    let spec = root.join(&run.spec);
    let mut cmd = Command::new(&bin);
    // a compiled run builds its checker with cargo, which must share this target directory
    host::clean_cargo_env(&mut cmd)
        .env("CARGO_TARGET_DIR", &target)
        .current_dir(spec.parent().unwrap_or(root.path()))
        .args(&mode.0)
        .arg("-workers")
        .arg(run.workers.to_string())
        .arg("-lib")
        .arg(root.join("third_party/CommunityModules/modules"))
        .arg("-metadir")
        .arg(format!("/var/tmp/tlamc-{}", run.tag))
        .arg("-config")
        .arg(&run.cfg)
        .arg(spec.file_name().unwrap_or(spec.as_os_str()));
    // the compile step is timed apart from the check: a first run builds and caches the checker
    let clock = WallClock::start();
    let status = host::run_merged(cmd, |line| log.tee(line, sink))?;
    host::check_status("tla-mc", status)?;
    log.tee(&clock.line(), sink)
}

/// The tla-mc checkout's commit, empty when git can't tell (the log header still gets written)
fn git_head(source: &std::path::Path) -> String {
    Command::new("git")
        .arg("-C")
        .arg(source)
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim_end().to_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_words_follow_the_shell_expansion() {
        assert_eq!(Mode::from_words("").0, Vec::<String>::new());
        assert_eq!(Mode::from_words(" -interpret  -x ").0, ["-interpret", "-x"]);
    }
}

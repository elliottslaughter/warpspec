//! Running `tla-gpu-gen`, the spec-to-Rust generator

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use crate::outcome::{Stop, StopKind, Verdict, parse_generator_failure, strip_ansi};

/// The generator flags `check` and `gen` share
#[derive(Clone, Debug, Default)]
pub struct GenFlags {
    pub libs: Vec<PathBuf>,
    pub int_bits: Option<u32>,
    pub skip_liveness: bool,
}

/// A model the generator wrote
#[derive(Debug)]
pub struct Generated {
    pub source: String,
    /// The generator's `note:` lines other than unchecked ASSUMEs, such as liveness skipped
    pub notes: Vec<String>,
    /// ASSUMEs the generator could not evaluate (`ASSUME 1 not checked: why`), which TLC
    /// checks before the search; a pass holds only if they are TRUE
    pub unchecked_assumptions: Vec<String>,
    /// Words, slots, initial states and whether deadlock is checked
    pub summary: Option<String>,
    pub seconds: f64,
}

/// `$WARPSPEC_GEN`, else `tla-gpu-gen` next to this executable, else on PATH, as an
/// absolute path because the generator runs in the spec's directory
pub fn locate() -> Result<PathBuf, Stop> {
    let found = find()?;
    std::path::absolute(&found)
        .map_err(|e| Stop::new(StopKind::Usage, format!("{}: {e}", found.display())))
}

fn find() -> Result<PathBuf, Stop> {
    if let Some(p) = std::env::var_os("WARPSPEC_GEN").filter(|v| !v.is_empty()) {
        let p = PathBuf::from(p);
        return if p.is_file() {
            Ok(p)
        } else {
            Err(Stop::new(
                StopKind::Usage,
                format!("WARPSPEC_GEN={} is not a file", p.display()),
            ))
        };
    }

    let name = format!("tla-gpu-gen{}", std::env::consts::EXE_SUFFIX);
    if let Some(sibling) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join(&name)))
        .filter(|p| p.is_file())
    {
        return Ok(sibling);
    }

    if let Some(found) = std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|d| d.join(&name))
            .find(|p| p.is_file())
    }) {
        return Ok(found);
    }

    Err(Stop::new(
        StopKind::Usage,
        "tla-gpu-gen not found next to warpspec or on PATH",
    )
    .with_hint("install both binaries with scripts/install.sh, or set WARPSPEC_GEN"))
}

/// Generates the model for `spec` and `cfg` into `out`; with `gpu` also what keeps it off
/// the GPU there (`--gpu-eligibility`), and with `msl` its MSL lowering there (metadata
/// beside it as .json). `bundled` is the directory holding the generator's own modules,
/// searched after the spec's directory and `--lib`
#[allow(clippy::too_many_arguments)]
pub fn generate(
    bin: &Path,
    spec: &Path,
    cfg: &Path,
    out: &Path,
    gpu: Option<&Path>,
    msl: Option<&Path>,
    flags: &GenFlags,
    bundled: &Path,
) -> Result<Generated, Verdict> {
    let dir = spec
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut cmd = Command::new(bin);
    cmd.arg(spec)
        .arg(cfg)
        .arg(out)
        .current_dir(dir)
        .env("RUST_BACKTRACE", "0")
        .env("RUST_LIB_BACKTRACE", "0");
    if let Some(bits) = flags.int_bits {
        cmd.arg("--int-bits").arg(bits.to_string());
    }
    if flags.skip_liveness {
        cmd.arg("--skip-liveness");
    }
    if let Some(g) = gpu {
        cmd.arg("--gpu-eligibility").arg(g);
    }
    if let Some(m) = msl {
        cmd.arg("--emit-msl").arg(m);
    }
    // the generator runs in the spec's directory, so a relative --lib is made absolute here
    for lib in flags.libs.iter().map(PathBuf::as_path).chain([bundled]) {
        cmd.arg("--lib")
            .arg(std::path::absolute(lib).unwrap_or_else(|_| lib.to_path_buf()));
    }

    let start = Instant::now();
    let output = cmd
        .output()
        .map_err(|e| Stop::new(StopKind::Usage, format!("run {}: {e}", bin.display())))?;
    let seconds = start.elapsed().as_secs_f64();
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        return Err(parse_generator_failure(&stderr));
    }

    let text = strip_ansi(&stderr);
    let (unchecked_assumptions, notes) = sort_notes(
        text.lines()
            .filter_map(|l| l.strip_prefix("note: "))
            .map(str::to_string),
    );
    // `<out>: 4 words, 45 slots, 1 initial states, deadlock check true`
    let summary = text
        .lines()
        .find(|l| l.contains(" words, ") && l.contains(" slots, "))
        .and_then(|l| l.rsplit_once(": "))
        .map(|(_, s)| s.to_string());
    let source = std::fs::read_to_string(out).map_err(|e| {
        Stop::new(
            StopKind::Generation,
            format!("read the generated model {}: {e}", out.display()),
        )
    })?;
    Ok(Generated {
        source,
        notes,
        unchecked_assumptions,
        summary,
        seconds,
    })
}

/// Splits the generator's notes (its `note: ` lines without the prefix) into the ASSUMEs it
/// could not evaluate and everything else, in order
fn sort_notes(notes: impl IntoIterator<Item = String>) -> (Vec<String>, Vec<String>) {
    notes
        .into_iter()
        .partition(|n| n.starts_with("ASSUME ") && n.contains(" not checked"))
}

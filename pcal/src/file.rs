//! What `pcal.trans File.tla` does to the file system: rewrite the module, keep the old text as
//! `File.old`, and write `File.cfg`

use std::fs;
use std::path::{Path, PathBuf};

use eyre::{Result, WrapErr, bail};

use crate::params::Params;
use crate::trans::{CfgOutput, build_cfg, perform_translation};
use crate::{PcalError, join_lines, split_lines};

/// How to translate a file
#[derive(Clone, Debug, Default)]
pub struct FileOptions {
    pub params: Params,
    /// Only report whether the file's translation is up to date; write nothing
    pub check: bool,
}

/// What translating a file did
#[derive(Clone, Debug, Default)]
pub struct FileReport {
    /// The module translated
    pub tla: PathBuf,
    /// The rewritten module's text differs from what was on disk
    pub changed: bool,
    /// Where the old text was kept, when the module was rewritten without `-noold`
    pub old: Option<PathBuf>,
    /// The `.cfg` written, if any
    pub cfg: Option<PathBuf>,
    /// pcal.trans's informational messages, in order
    pub messages: Vec<String>,
}

/// The `.tla` file `arg` names: a path ending in `.tla` (any case), or one with no extension,
/// to which `.tla` is added, as pcal.trans reads its argument
pub fn resolve_input(arg: &Path) -> Result<PathBuf> {
    let name = arg
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| eyre::eyre!("Input file {} has no name", arg.display()))?;
    if !name.contains('.') {
        return Ok(arg.with_file_name(format!("{name}.tla")));
    }
    if !name.to_lowercase().ends_with(".tla") {
        bail!("Command-line error: Input file has extension other than tla.");
    }
    Ok(arg.to_path_buf())
}

/// Translates the module `arg` names. A translation error comes back as a [`PcalError`] inside
/// the report, which `downcast_ref` recovers for its position
pub fn translate_file(arg: &Path, options: &FileOptions) -> Result<FileReport> {
    let tla = resolve_input(arg)?;
    let text = fs::read_to_string(&tla)
        .wrap_err_with(|| format!("Input file {} not found", tla.display()))?;
    let mut params = options.params.clone();
    let translation = perform_translation(&split_lines(&text), &mut params)
        .map_err(eyre::Report::new::<PcalError>)?;
    let new_text = join_lines(&translation.lines);
    let mut report = FileReport {
        changed: new_text != text,
        tla: tla.clone(),
        messages: translation.messages,
        ..FileReport::default()
    };
    if options.check {
        return Ok(report);
    }

    let stem = tla.with_extension("");
    if !params.no_old {
        let old = stem.with_extension("old");
        fs::write(&old, &text).wrap_err_with(|| {
            format!(
                "Could not rename input file {} to {}",
                tla.display(),
                old.display()
            )
        })?;
        report.old = Some(old);
    }
    fs::write(&tla, &new_text)
        .wrap_err_with(|| format!("Could not write file {}", tla.display()))?;
    report
        .messages
        .push(format!("New file {} written.", tla.display()));

    if params.nocfg {
        return Ok(report);
    }
    let cfg_path = stem.with_extension("cfg");
    let existing = match fs::read_to_string(&cfg_path) {
        Ok(text) => Some(split_lines(&text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => {
            report.messages.push(format!(
                "File {}.cfg is read only, new version not written.",
                stem.display()
            ));
            return Ok(report);
        }
    };
    let CfgOutput {
        lines,
        kept_specification,
    } = build_cfg(existing.as_deref(), &params, &translation.flags);
    if kept_specification {
        report.messages.push(format!(
            "File {}.cfg already contains SPECIFICATION statement,\n   so new one not written.",
            stem.display()
        ));
    }
    fs::write(&cfg_path, join_lines(&lines))
        .wrap_err_with(|| format!("Could not write file {}", cfg_path.display()))?;
    report
        .messages
        .push(format!("New file {} written.", cfg_path.display()));
    report.cfg = Some(cfg_path);
    Ok(report)
}

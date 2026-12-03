//! `warpspec pcal`: translates the PlusCal algorithm in a `.tla` file with the pure-Rust port of
//! pcal.trans (`warpspec-pcal`), writing the translation, `File.old` and `File.cfg` as
//! pcal.trans does, or with `--check` only reporting whether the translation is up to date

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Args;
use color_eyre::eyre;
use warpspec_pcal::{FairnessOption, FileOptions, FileReport, Params, PcalError, translate_file};

#[derive(Args)]
pub struct PcalArgs {
    /// The module holding the algorithm (`.tla` may be left off)
    pub spec: PathBuf,
    /// Conjoin weak fairness of each process's next-state action to Spec (`-wf`)
    #[arg(long, group = "fairness")]
    pub wf: bool,
    /// Conjoin strong fairness of each process's next-state action to Spec (`-sf`)
    #[arg(long, group = "fairness")]
    pub sf: bool,
    /// Conjoin weak fairness of the whole next-state action to Spec (`-wfNext`)
    #[arg(long, group = "fairness")]
    pub wf_next: bool,
    /// Conjoin no fairness to Spec, even with --termination (`-nof`)
    #[arg(long, group = "fairness")]
    pub nof: bool,
    /// Add `PROPERTY Termination` to the .cfg; the default fairness becomes --wf
    /// (`-termination`)
    #[arg(long)]
    pub termination: bool,
    /// Do not write the .cfg (`-nocfg`)
    #[arg(long)]
    pub nocfg: bool,
    /// Do not keep the old text as File.old (`-noold`)
    #[arg(long)]
    pub noold: bool,
    /// Add missing labels instead of reporting them (`-label`)
    #[arg(long)]
    pub label: bool,
    /// Add missing labels and list them (`-reportLabels`)
    #[arg(long)]
    pub report_labels: bool,
    /// Name added labels ROOT1, ROOT2, ... [default: Lbl_] (`-labelRoot`)
    #[arg(long, value_name = "ROOT")]
    pub label_root: Option<String>,
    /// The width translated lines try to fit, at least 60 [default: 78] (`-lineWidth`)
    #[arg(long, value_name = "N")]
    pub line_width: Option<i32>,
    /// No stuttering step once every process is done (`-noDoneDisjunct`)
    #[arg(long)]
    pub no_done_disjunct: bool,
    /// The PlusCal version the algorithm is written for (`-version`)
    #[arg(long, value_name = "VERSION")]
    pub pcal_version: Option<String>,
    /// Only check that the file's translation is up to date: write nothing, exit 1 if not
    #[arg(long)]
    pub check: bool,
    /// Print one JSON object on stdout instead of lines of text
    #[arg(long)]
    pub json: bool,
}

/// pcal.trans's single-dash options, which `warpspec pcal` also accepts, and their long forms
const JAVA_OPTIONS: &[(&str, &str)] = &[
    ("-wf", "--wf"),
    ("-sf", "--sf"),
    ("-wfNext", "--wf-next"),
    ("-nof", "--nof"),
    ("-termination", "--termination"),
    ("-nocfg", "--nocfg"),
    ("-noold", "--noold"),
    ("-label", "--label"),
    ("-reportLabels", "--report-labels"),
    ("-labelRoot", "--label-root"),
    ("-lineWidth", "--line-width"),
    ("-noDoneDisjunct", "--no-done-disjunct"),
    ("-version", "--pcal-version"),
];

/// Rewrites pcal.trans's single-dash options after `pcal` to their long forms, so
/// `warpspec pcal -wf -termination Spec.tla` works as `pcal.trans -wf -termination Spec`
pub fn rewrite_java_options(args: Vec<std::ffi::OsString>) -> Vec<std::ffi::OsString> {
    let Some(at) = args.iter().position(|a| a == "pcal") else {
        return args;
    };
    if args[1..at]
        .iter()
        .any(|a| !a.to_string_lossy().starts_with('-'))
    {
        return args;
    }
    args.into_iter()
        .enumerate()
        .map(|(i, a)| {
            if i <= at {
                return a;
            }
            let long = a
                .to_str()
                .and_then(|s| JAVA_OPTIONS.iter().find(|(java, _)| *java == s))
                .map(|(_, long)| (*long).into());
            long.unwrap_or(a)
        })
        .collect()
}

impl PcalArgs {
    fn params(&self) -> Result<Params, PcalError> {
        let mut params = Params {
            check_termination: self.termination,
            no_old: self.noold,
            nocfg: self.nocfg,
            no_done_disjunct: self.no_done_disjunct,
            label_flag: self.label || self.report_labels,
            report_labels_flag: self.report_labels,
            ..Params::default()
        };
        params.fairness_option = if self.wf {
            FairnessOption::Wf
        } else if self.sf {
            FairnessOption::Sf
        } else if self.wf_next {
            FairnessOption::WfNext
        } else if self.nof {
            FairnessOption::Nof
        } else {
            FairnessOption::None
        };
        if let Some(root) = &self.label_root {
            params.set_label_root(root)?;
        }
        if let Some(width) = self.line_width {
            params.set_line_width(width)?;
        }
        if let Some(version) = &self.pcal_version {
            params.process_version(version).map_err(|_| {
                PcalError::new(
                    warpspec_pcal::ErrorKind::Options,
                    "Command-line error: Bad version number.",
                )
            })?;
        }
        params.finish_fairness(self.nof);
        Ok(params)
    }
}

/// Runs `warpspec pcal`
pub fn run(args: &PcalArgs) -> ExitCode {
    let file = args.spec.display().to_string();
    let result = args.params().map_err(eyre::Report::new).and_then(|params| {
        translate_file(
            &args.spec,
            &FileOptions {
                params,
                check: args.check,
            },
        )
    });
    match result {
        Ok(report) => success(args, &report),
        Err(e) => failure(args, &file, &e),
    }
}

fn success(args: &PcalArgs, report: &FileReport) -> ExitCode {
    let stale = args.check && report.changed;
    if args.json {
        let mut out = serde_json::json!({
            "file": report.tla,
            "ok": !stale,
            "messages": report.messages,
        });
        if args.check {
            out["up_to_date"] = serde_json::json!(!report.changed);
        } else {
            out["changed"] = serde_json::json!(report.changed);
            out["old"] = serde_json::json!(report.old);
            out["cfg"] = serde_json::json!(report.cfg);
        }
        println!("{out}");
    } else {
        for message in &report.messages {
            println!("{message}");
        }
        if args.check {
            if stale {
                eprintln!(
                    "{}: the PlusCal translation is out of date; run `warpspec pcal {}`",
                    report.tla.display(),
                    report.tla.display()
                );
            } else {
                println!("{}: translation is up to date", report.tla.display());
            }
        }
    }
    if stale {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn failure(args: &PcalArgs, file: &str, e: &eyre::Report) -> ExitCode {
    let pcal = e.downcast_ref::<PcalError>();
    let span = pcal.and_then(|p| p.span);
    if args.json {
        let error = serde_json::json!({
            "kind": pcal.map_or("io", |p| p.kind.as_str()),
            "message": pcal.map_or_else(|| format!("{e:#}"), |p| p.message.clone()),
            "file": file,
            "line": span.map(|s| s.line),
            "column": span.map(|s| s.column),
        });
        println!(
            "{}",
            serde_json::json!({"file": file, "ok": false, "error": error})
        );
    } else {
        let at = match span {
            Some(s) => format!("{file}:{}:{}", s.line, s.column),
            None => file.to_string(),
        };
        let message = pcal.map_or_else(|| format!("{e:#}"), |p| p.message.clone());
        eprintln!("{at}: error: {message}");
    }
    ExitCode::from(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_options_become_long_options() {
        let args: Vec<std::ffi::OsString> = [
            "warpspec",
            "pcal",
            "-wf",
            "-labelRoot",
            "L",
            "-termination",
            "S.tla",
        ]
        .iter()
        .map(Into::into)
        .collect();
        let out: Vec<String> = rewrite_java_options(args)
            .into_iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            out,
            [
                "warpspec",
                "pcal",
                "--wf",
                "--label-root",
                "L",
                "--termination",
                "S.tla"
            ]
        );
        // other subcommands keep their arguments
        let check: Vec<std::ffi::OsString> = ["warpspec", "check", "-wf"]
            .iter()
            .map(Into::into)
            .collect();
        assert_eq!(rewrite_java_options(check.clone()), check);
    }

    #[test]
    fn termination_defaults_to_weak_fairness() {
        use clap::Parser;
        #[derive(Parser)]
        struct Wrap {
            #[command(flatten)]
            args: PcalArgs,
        }
        let w = Wrap::try_parse_from(["x", "--termination", "S.tla"]).unwrap();
        assert_eq!(w.args.params().unwrap().fairness_option, FairnessOption::Wf);
        let w = Wrap::try_parse_from(["x", "--termination", "--nof", "S.tla"]).unwrap();
        assert_eq!(
            w.args.params().unwrap().fairness_option,
            FairnessOption::Nof
        );
        assert!(Wrap::try_parse_from(["x", "--wf", "--sf", "S.tla"]).is_err());
    }
}

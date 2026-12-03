//! `warpspec pcal` on copies of `pcal/tests/fixtures`: the files it writes match pcal.trans's
//! (`pcal/tests/fixtures/expected`), `--check` tells a current translation from a stale one,
//! and `--json` reports errors with their positions

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../pcal/tests/fixtures")
}

fn pcal(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_warpspec"))
        .arg("pcal")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run warpspec pcal")
}

fn copy_fixture(dir: &Path, name: &str) -> String {
    let text = fs::read_to_string(fixtures().join(format!("{name}.tla"))).unwrap();
    fs::write(dir.join(format!("{name}.tla")), &text).unwrap();
    text
}

fn expected(name: &str, ext: &str) -> String {
    fs::read_to_string(fixtures().join("expected").join(format!("{name}.{ext}"))).unwrap()
}

fn json(o: &Output) -> Value {
    serde_json::from_slice(&o.stdout).unwrap_or_else(|e| {
        panic!(
            "not one JSON object ({e}): {}\n{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        )
    })
}

#[test]
fn writes_what_pcal_trans_writes() {
    let dir = tempfile::tempdir().unwrap();
    let original = copy_fixture(dir.path(), "CMultiProc");
    // pcal.trans's own spelling of the options, and the file named without .tla
    let out = pcal(dir.path(), &["-wf", "CMultiProc"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let tla = fs::read_to_string(dir.path().join("CMultiProc.tla")).unwrap();
    // -wf only adds fairness to processes that have none, and both are already fair
    assert_eq!(tla, expected("CMultiProc", "tla"));
    assert_eq!(
        fs::read_to_string(dir.path().join("CMultiProc.cfg")).unwrap(),
        expected("CMultiProc", "cfg")
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("CMultiProc.old")).unwrap(),
        original
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("New file CMultiProc.cfg written."),
        "{stdout}"
    );
}

#[test]
fn check_reports_stale_translations_without_writing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Renamed.tla");
    fs::write(&path, expected("Renamed", "tla")).unwrap();
    let current = pcal(dir.path(), &["--check", "--json", "Renamed.tla"]);
    assert!(current.status.success());
    assert_eq!(json(&current)["up_to_date"], Value::Bool(true));

    let stale = expected("Renamed", "tla").replace("t_A' = [t_A EXCEPT", "t_A' = [t_A  EXCEPT");
    fs::write(&path, &stale).unwrap();
    let out = pcal(dir.path(), &["--check", "--json", "Renamed.tla"]);
    assert_eq!(out.status.code(), Some(1));
    let v = json(&out);
    assert_eq!(v["up_to_date"], Value::Bool(false));
    assert_eq!(v["ok"], Value::Bool(false));
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        stale,
        "--check must not write"
    );
    assert!(!dir.path().join("Renamed.old").exists());
    assert!(!dir.path().join("Renamed.cfg").exists());
}

#[test]
fn errors_carry_positions() {
    let dir = tempfile::tempdir().unwrap();
    copy_fixture(dir.path(), "MissingLabel");
    let out = pcal(dir.path(), &["--json", "--nocfg", "MissingLabel.tla"]);
    assert_eq!(out.status.code(), Some(1));
    let v = json(&out);
    assert_eq!(v["ok"], Value::Bool(false));
    assert_eq!(v["error"]["kind"], "parse");
    assert_eq!(
        v["error"]["message"],
        expected("MissingLabel", "err").trim_end()
    );
    assert_eq!(
        (v["error"]["line"].as_u64(), v["error"]["column"].as_u64()),
        (Some(7), Some(6))
    );

    let text = pcal(dir.path(), &["MissingLabel.tla"]);
    let stderr = String::from_utf8_lossy(&text.stderr);
    assert!(
        stderr.starts_with("MissingLabel.tla:7:6: error: Missing label"),
        "{stderr}"
    );
    assert!(!dir.path().join("MissingLabel.old").exists());
}

#[test]
fn bad_options_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    copy_fixture(dir.path(), "UniFeatures");
    let out = pcal(dir.path(), &["--line-width", "40", "UniFeatures.tla"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("at least 60"));
    let out = pcal(dir.path(), &["--wf", "--sf", "UniFeatures.tla"]);
    assert!(!out.status.success());
    let out = pcal(dir.path(), &["UniFeatures.txt"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("extension other than tla"));
}

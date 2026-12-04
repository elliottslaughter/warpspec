//! `--io-record`, `--io-replay` and `--no-effects`: a second generator run over the same
//! inputs sees the files and processes as the first saw them, and with `--no-effects`
//! writes nothing and starts nothing

use std::path::Path;
use std::process::{Command, Output};

/// Writes a CSV row, starts a process that counts the rows, logs that it ran and empties the
/// file, then counts the rows again: a live run sees 1 and then 0, and a run after it, over
/// the files that one left, sees the same only by replaying its record
const SPEC: &str = r#"---- MODULE Rp ----
EXTENDS TLC, IOUtils, CSV
VARIABLE x
ASSUME CSVWrite("%1$s", <<1>>, "rows.csv")
ASSUME IOExec(<<"sh", "-c", "echo run >> log.txt; wc -l < rows.csv | tr -d ' '; : > rows.csv">>).stdout = "1\n"
ASSUME CSVRecords("rows.csv") = 0
Init == x = 0
Next == UNCHANGED x
====
"#;

fn generate(dir: &Path, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tla-gpu-gen"))
        .args(["Rp.tla", "Rp.cfg", "out.rs"])
        .args(extra)
        .current_dir(dir)
        .output()
        .expect("run the generator")
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn read(dir: &Path, f: &str) -> String {
    std::fs::read_to_string(dir.join(f)).unwrap_or_else(|e| panic!("{f}: {e}"))
}

#[test]
fn replay_sees_what_the_recorded_run_saw() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let dir = dir.path();
    std::fs::write(dir.join("Rp.tla"), SPEC).expect("write the spec");
    std::fs::write(dir.join("Rp.cfg"), "INIT Init\nNEXT Next\n").expect("write the cfg");

    // the first run writes the row before the process starts, which then empties the file,
    // and runs the process once although the generator stages the model several times
    let out = generate(dir, &["--io-record", "rec.json"]);
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(read(dir, "log.txt"), "run\n");
    assert_eq!(read(dir, "rows.csv"), "");
    let rec: serde_json::Value = serde_json::from_str(&read(dir, "rec.json")).expect("JSON");
    assert_eq!(rec["ran"].as_object().map(|m| m.len()), Some(1), "{rec}");
    assert!(
        rec["seen"]
            .as_object()
            .is_some_and(|m| m.keys().any(|k| k.ends_with("rows.csv"))),
        "{rec}"
    );

    // a live second run would count no rows, and so fail the ASSUME; the replay counts the
    // one the first run saw and starts nothing
    let out = generate(dir, &["--no-effects", "--io-replay", "rec.json"]);
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(read(dir, "log.txt"), "run\n");
    assert_eq!(read(dir, "rows.csv"), "");

    // with nothing to replay, --no-effects refuses the process rather than start it, and
    // writes no row before it
    std::fs::write(dir.join("empty.json"), "{}").expect("write the record");
    let out = generate(dir, &["--no-effects", "--io-replay", "empty.json"]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(
        text(&out).contains("which --no-effects forbids and no --io-replay record holds"),
        "{}",
        text(&out)
    );
    assert_eq!(read(dir, "log.txt"), "run\n");
    assert_eq!(read(dir, "rows.csv"), "");

    // a record missing its parts replays a run that did nothing, so a live run proceeds
    std::fs::write(dir.join("rows.csv"), "").expect("empty rows.csv");
    let out = generate(dir, &["--io-replay", "empty.json"]);
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(read(dir, "log.txt"), "run\nrun\n");

    // a field no record has is refused rather than read as nothing, such as a map from
    // path to text
    std::fs::write(dir.join("old.json"), r#"{"rows.csv": "1\n"}"#).expect("write the record");
    let out = generate(dir, &["--io-replay", "old.json"]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(
        text(&out).contains(r#"an I/O record with the field "rows.csv""#),
        "{}",
        text(&out)
    );
}

/// Reads a file before any process runs, through a directory and a link that the last
/// process removes, then runs one that rewrites it and writes another, and one that replaces
/// that other with a directory; TLC passes every ASSUME
const ORDER_SPEC: &str = r#"---- MODULE Rp ----
EXTENDS TLC, IOUtils
VARIABLE x
O == [format |-> "TXT", charset |-> "UTF-8", openOptions |-> <<"WRITE">>]
ASSUME Deserialize("f.txt", O).stdout = "one"
ASSUME Deserialize("sub/../f.txt", O).stdout = "one" /\ Deserialize("ln/g.txt", O).stdout = "g"
ASSUME IOExec(<<"sh", "-c", "printf two > f.txt; printf a > d">>).exitValue = 0
ASSUME Deserialize("f.txt", O).stdout = "two" /\ Deserialize("d", O).stdout = "a"
ASSUME IOExec(<<"sh", "-c", "rm d; mkdir d; rm -r sub ln real">>).exitValue = 0
ASSUME Deserialize("d", O).stderr = "Deserialize error reading from the file: java.io.IOException: Is a directory"
Init == x = 0
Next == UNCHANGED x
====
"#;

// the fixture makes a symbolic link, which Windows lets only some users make
#[cfg(unix)]
#[test]
fn replay_keeps_reads_before_processes_and_files_they_replace() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let dir = dir.path();
    std::fs::write(dir.join("Rp.tla"), ORDER_SPEC).expect("write the spec");
    std::fs::write(dir.join("Rp.cfg"), "INIT Init\nNEXT Next\n").expect("write the cfg");
    std::fs::write(dir.join("f.txt"), "one").expect("write f.txt");
    std::fs::create_dir(dir.join("sub")).expect("make sub");
    std::fs::create_dir(dir.join("real")).expect("make real");
    std::fs::write(dir.join("real/g.txt"), "g").expect("write g.txt");
    std::os::unix::fs::symlink("real", dir.join("ln")).expect("link ln");

    let out = generate(dir, &["--io-record", "rec.json"]);
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(read(dir, "f.txt"), "two");
    assert!(dir.join("d").is_dir());
    assert!(!dir.join("sub").exists() && !dir.join("ln").exists());

    // the disk now holds what the processes left, so only the record shows the first read
    // saw "one" through sub and ln, which are gone, and the file d before it became a
    // directory
    let out = generate(dir, &["--no-effects", "--io-replay", "rec.json"]);
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(read(dir, "f.txt"), "two");
}

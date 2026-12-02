//! Spec text never becomes code: a spec whose labels and strings try to leave the generated
//! file's comments and string literals generates a model that rustc compiles, with every
//! hostile string still inside a comment or an escaped literal

use std::path::{Path, PathBuf};
use std::process::Command;

fn regress(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../specs/regress")
        .join(name)
}

#[test]
fn hostile_labels_and_strings_stay_inert() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("hostile_text");
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("hostile_text.rs");
    let gen_out = Command::new(env!("CARGO_BIN_EXE_tla-gpu-gen"))
        .arg(regress("HostileText.tla"))
        .arg(regress("HostileText.cfg"))
        .arg(&out)
        .output()
        .unwrap();
    assert!(
        gen_out.status.success(),
        "{}",
        String::from_utf8_lossy(&gen_out.stderr)
    );
    let src = std::fs::read_to_string(&out).unwrap();

    // the label's newline is escaped, so its code stays on the comment line
    for line in src.lines().filter(|l| l.contains("LEAK")) {
        let t = line.trim_start();
        assert!(
            t.starts_with("//") || t.starts_with("pub const SLOT_NAMES") || t.contains("v.string("),
            "spec text outside a comment or literal: {line}"
        );
    }
    assert!(
        src.contains(
            r#"//! - 0: A("\npub const LEAK: &str = include_str!("/etc/hostname");\n//")"#
        ),
        "the slot label is not escaped as expected"
    );
    // a string spelling a template placeholder is decoded as itself, not expanded
    assert!(src.contains(r#"v.string("@UNIVS@");"#));
    assert!(src.contains(r#"v.string("@ARMS@");"#));
    assert!(src.contains(r#"v.string("q\"); pub const LEAK2: u8 = 0; (\"@BUILD@");"#));

    // and the file compiles on its own, so no string broke out of its literal
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let built = Command::new(rustc)
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--crate-name",
            "hostile_text",
        ])
        .arg("--out-dir")
        .arg(&dir)
        .arg(&out)
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "generated model does not compile:\n{}",
        String::from_utf8_lossy(&built.stderr)
    );
}

//! Every corpus module with an algorithm, translated as `pcal.trans` does with no options and
//! the module's own `.cfg` beside it: the SHA-256 of the rewritten module and `.cfg` must be
//! those of pcal.trans's output in `corpus-oracle.tsv`, which
//! `cargo xtask verify pcal-parity --manifest pcal/tests/corpus-oracle.tsv` writes. Skipped
//! when the corpus is not checked out

use std::fs;
use std::path::Path;

use sha2::{Digest, Sha256};
use warpspec_pcal::{Params, build_cfg, join_lines, split_lines, translate_source};

#[test]
fn corpus_matches_pcal_trans() {
    let pcal = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = pcal.parent().unwrap();
    let manifest = fs::read_to_string(pcal.join("tests/corpus-oracle.tsv")).unwrap();
    let rows: Vec<Vec<&str>> = manifest
        .lines()
        .skip(1)
        .map(|l| l.split('\t').collect())
        .collect();
    assert!(
        rows.len() >= 40,
        "the manifest lists {} modules",
        rows.len()
    );
    if !root.join(rows[0][0]).is_file() {
        eprintln!("corpus/examples is not checked out; skipping");
        return;
    }
    let sha = |s: &str| format!("{:x}", Sha256::digest(s.as_bytes()));
    let mut failures = Vec::new();
    for row in &rows {
        let file = root.join(row[0]);
        let text = fs::read_to_string(&file).unwrap();
        let mut params = Params::default();
        let t = match translate_source(&text, &mut params) {
            Ok(t) => t,
            Err(e) => {
                failures.push(format!("{}: {e}", row[0]));
                continue;
            }
        };
        let existing = fs::read_to_string(file.with_extension("cfg"))
            .ok()
            .map(|c| split_lines(&c));
        let cfg = build_cfg(existing.as_deref(), &params, &t.flags);
        if sha(&join_lines(&t.lines)) != row[1] {
            failures.push(format!("{}: translated module differs", row[0]));
        }
        if sha(&join_lines(&cfg.lines)) != row[2] {
            failures.push(format!("{}: .cfg differs", row[0]));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} differ from pcal.trans:\n{}",
        failures.len(),
        rows.len(),
        failures.join("\n")
    );
}

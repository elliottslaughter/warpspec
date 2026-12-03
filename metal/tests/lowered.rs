//! The generator's MSL lowering (gen/src/emit_msl.rs) of the checked-in models in model/gen,
//! run on Metal against TLC's counts
#![cfg(target_os = "macos")]

#[path = "../../gen/src/emit_msl.rs"]
#[allow(dead_code)]
mod emit_msl;

use std::path::Path;

use warpspec_metal::bfs::{self, Options};
use warpspec_metal::runtime::Gpu;
use warpspec_metal::{Model, ModelMeta};

fn lowered(name: &str) -> Model {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../model/gen/{name}.rs"));
    let src = std::fs::read_to_string(&path).expect("read the model");
    let low = emit_msl::lower(&src, name).unwrap_or_else(|e| panic!("{name}: {e}"));
    let meta: ModelMeta = serde_json::from_value(low.meta).expect("metadata");
    Model {
        meta,
        msl: low.msl,
        defines: Vec::new(),
    }
}

fn check(name: &str, slots_log2: u32, frontier: u64, want: (u64, u64, u64)) {
    let model = lowered(name);
    let opts = Options::fixed(slots_log2, frontier);
    let out = bfs::run(&model, &opts).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    eprintln!(
        "{name}: {:?} search {:.3} s gpu {:.3} s compile {:.3} s",
        out.totals, out.seconds, out.gpu_s, out.compile_s
    );
    assert_eq!(out.stop, None, "{name}");
    assert_eq!(
        (out.totals.distinct, out.totals.gen_all, out.totals.depth),
        want,
        "{name}"
    );
}

/// Every checked-in model lowers, and its MSL compiles
#[test]
fn every_model_lowers_and_compiles() {
    let gpu = Gpu::new().expect("a Metal device");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../model/gen");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .expect("model/gen")
        .filter_map(|e| {
            e.ok()?
                .path()
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
        })
        .collect();
    names.sort();
    let mut failed = Vec::new();
    for name in &names {
        let src = std::fs::read_to_string(dir.join(format!("{name}.rs"))).unwrap();
        let res = emit_msl::lower(&src, name)
            .map_err(|b| b.to_string())
            .and_then(|low| {
                let meta: ModelMeta =
                    serde_json::from_value(low.meta).map_err(|e| e.to_string())?;
                let m = Model {
                    meta,
                    msl: low.msl,
                    defines: Vec::new(),
                };
                gpu.compile(&m.source())
                    .map(|_| ())
                    .map_err(|e| format!("{e}"))
            });
        if let Err(e) = res {
            failed.push(format!("{name}: {e}"));
        }
    }
    assert!(
        failed.is_empty(),
        "{} of {} failed:\n{}",
        failed.len(),
        names.len(),
        failed.join("\n\n")
    );
}

#[test]
fn ewd998_n3_matches_tlc() {
    check("ewd998_n3", 22, 1 << 20, (1_520_618, 11_238_019, 59));
}

#[test]
fn lm_c8_matches_tlc() {
    check("lm_c8", 23, 1 << 21, (2_763_329, 10_216_216, 72));
}

#[test]
fn kvs_small_matches_tlc() {
    check("kvs_small", 23, 1 << 22, (3_409_605, 56_349_379, 23));
}

#[test]
fn pc_a4_matches_tlc() {
    check("pc_a4", 26, 1 << 23, (21_180_165, 299_056_063, 34));
}

#[test]
fn kvs_medium_matches_tlc() {
    check("kvs_medium", 26, 1 << 23, (17_220_672, 365_609_473, 22));
}

/// From a 2^18-slot table that may grow, ahead of a fill or (with the load trigger off)
/// after one, the counts are the fixed table's
#[test]
fn growing_tables_keep_tlc_counts() {
    for (name, want) in [
        ("kvs_small", (3_409_605, 56_349_379, 23)),
        ("lm_c8", (2_763_329, 10_216_216, 72)),
    ] {
        let model = lowered(name);
        for grow_load in [0.5, 2.0] {
            let opts = Options {
                max_slots_log2: 26,
                grow_load,
                ..Options::fixed(18, 1 << 22)
            };
            let out = bfs::run(&model, &opts).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            eprintln!("{name} grow_load {grow_load}: {:?}", out.grows);
            assert_eq!(out.stop, None, "{name}");
            assert_eq!(
                (out.totals.distinct, out.totals.gen_all, out.totals.depth),
                want,
                "{name} grow_load {grow_load}"
            );
            assert!(!out.grows.is_empty(), "{name}");
        }
    }
}

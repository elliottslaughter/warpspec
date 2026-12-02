//! Shard packing and the shard crates `verify gpu-build` writes

use std::path::Path;

use xtask::verify::bundle::{
    Shard, gen_kernels_block, kernels_prelude, pack_shards, shard_ptx_name,
};
use xtask::verify::compact::{buckets_for, per_bucket};

fn models(sizes: &[(&str, u64)]) -> Vec<(String, u64)> {
    sizes.iter().map(|(n, s)| (n.to_string(), *s)).collect()
}

fn shard(names: &[&str], bytes: u64) -> Shard {
    Shard {
        models: names.iter().map(|n| n.to_string()).collect(),
        bytes,
    }
}

#[test]
fn first_fit_decreasing_packs_largest_first() {
    let packed = pack_shards(
        &models(&[("a", 3), ("b", 6), ("c", 4), ("d", 2), ("e", 5)]),
        10,
    );
    // sorted 6 5 4 3 2: b, then e beside it would make 11, so e opens a shard; c joins b
    // (10), d and a join e (5 + 3 + 2)
    assert_eq!(
        packed,
        vec![shard(&["b", "c"], 10), shard(&["e", "a", "d"], 10)]
    );
}

#[test]
fn a_model_larger_than_the_cap_gets_its_own_shard() {
    let packed = pack_shards(
        &models(&[("small", 100), ("huge", 9_000), ("mid", 700)]),
        1_000,
    );
    assert_eq!(
        packed,
        vec![shard(&["huge"], 9_000), shard(&["mid", "small"], 800)]
    );
}

#[test]
fn equal_sizes_pack_in_name_order_whatever_the_input_order() {
    let a = pack_shards(&models(&[("z", 5), ("y", 5), ("x", 5)]), 10);
    let b = pack_shards(&models(&[("x", 5), ("z", 5), ("y", 5)]), 10);
    assert_eq!(a, b);
    assert_eq!(a, vec![shard(&["x", "y"], 10), shard(&["z"], 5)]);
    assert!(pack_shards(&[], 10).is_empty());
    assert_eq!(shard_ptx_name(3), "verify_shard_3.ptx");
}

#[test]
fn shard_crates_reuse_the_kernels_prelude() {
    let lib = "#![no_std]\nmacro_rules! gen_kernels {\n    () => {};\n}\n\ngen_kernels! {\n    a => \"x\": a_seed;\n}\n";
    assert_eq!(
        kernels_prelude(lib).unwrap(),
        "#![no_std]\nmacro_rules! gen_kernels {\n    () => {};\n}\n\n"
    );
    assert!(kernels_prelude("no invocation\n").is_err());
    assert!(kernels_prelude("\ngen_kernels! {\n}\n\ngen_kernels! {\n}\n").is_err());
    let block = gen_kernels_block(
        &["s_a".to_string()],
        Path::new("/b/model/verify"),
        "shard 0",
    );
    assert_eq!(
        block,
        "// shard 0\ngen_kernels! {\n    s_a => \"/b/model/verify/s_a.rs\": s_a_seed, s_a_expand, s_a_expand_inline, s_a_filter, s_a_vinsert;\n}\n"
    );
}

#[test]
fn the_repo_kernels_crate_splits_before_its_model_gen_kernels() {
    let lib = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../kernels/src/lib.rs"),
    )
    .unwrap();
    let prelude = kernels_prelude(&lib).unwrap();
    assert!(prelude.contains("macro_rules! gen_kernels"));
    assert!(!prelude.contains("model/gen/ewd998_n3.rs"));
    assert!(lib[prelude.len()..].starts_with("gen_kernels! {\n    ewd998_n3 =>"));
    // the liveness list names the built-in live_* models a shard does not declare
    assert!(prelude.contains("macro_rules! gen_live_kernels"));
    assert!(!prelude.contains("\ngen_live_kernels! {"));
    assert!(!prelude.contains("live_counter_lseed"));
}

#[test]
fn compact_buckets_match_the_cset_layout() {
    assert_eq!(per_bucket(128), 8);
    assert_eq!(per_bucket(1 << 28), 12);
    assert_eq!(buckets_for(1000, 0.9), 139);
    assert_eq!(buckets_for(1, 0.9), 16);
}

//! Functions whose domain changes at run time generate as maps: a domain bitset over a
//! universe of keys and a value per key. The fixtures' counts against TLC are checked by
//! `cargo xtask verify sweep-check`; these tests pin the types the generator picks, that the
//! models compile, and that what it cannot lower is refused rather than approximated

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn regress(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../specs/regress")
        .join(name)
}

fn generate(spec: &Path, cfg: &Path, out: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tla-gpu-gen"))
        .arg(spec)
        .arg(cfg)
        .arg(out)
        .output()
        .unwrap()
}

/// Generates a fixture and compiles the model on its own; returns its source
fn generate_and_build(name: &str, cfg: &str) -> String {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("maps");
    std::fs::create_dir_all(&dir).unwrap();
    let crate_name = cfg.trim_end_matches(".cfg").to_lowercase();
    let out = dir.join(format!("{crate_name}.rs"));
    let g = generate(&regress(name), &regress(cfg), &out);
    assert!(g.status.success(), "{}", String::from_utf8_lossy(&g.stderr));
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let built = Command::new(rustc)
        .args(["--edition", "2024", "--crate-type", "lib", "--crate-name"])
        .arg(&crate_name)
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
    std::fs::read_to_string(&out).unwrap()
}

#[test]
fn zero_based_sequences_and_init_domains_pack_as_maps() {
    let src = generate_and_build("MapZSeq.tla", "MapZSeq.cfg");
    // 121 zero-based sequences of up to 4 elements from TypeOK: keys 0..3, values 0..2
    assert!(src.contains("//! - s: function over a subset of 4 keys -> 0..2"));
    // Init's functions on 0..n for n = 0..4, typed from Init: keys 0..4 and nothing more,
    // as `DOMAIN f \ {i}` asks for no key i can be outside the domain
    assert!(src.contains("//! - f: function over a subset of 5 keys -> -1..30"));
    assert!(src.contains("pub const INIT: [State; 121]"));
}

#[test]
fn bags_widen_their_keys_from_next() {
    let src = generate_and_build("MapBag.tla", "MapBag.cfg");
    // Init gives keys "a" and "b"; Send stores "c"
    assert!(src.contains("//! - net: function over a subset of 3 keys -> 0..31"));
}

#[test]
fn counterexample_fixture_builds() {
    let src = generate_and_build("MapZSeq.tla", "MapZSeqTrace.cfg");
    assert!(src.contains("pub const INVARIANT_NAMES"));
    assert!(src.contains("Bad"));
}

#[test]
fn choose_over_runtime_function_images_is_refused() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("maps_refuse");
    std::fs::create_dir_all(&dir).unwrap();
    let spec = dir.join("MapChoose.tla");
    let cfg = dir.join("MapChoose.cfg");
    std::fs::write(
        &spec,
        r"---- MODULE MapChoose ----
EXTENDS Integers
VARIABLE d
Init == d \in {{0}, {0, 1}}
Next == d' = d
Inv == (CHOOSE g \in {[x \in d |-> k] : k \in d} : TRUE) /= <<>>
====
",
    )
    .unwrap();
    std::fs::write(&cfg, "INIT Init\nNEXT Next\nINVARIANT Inv\n").unwrap();
    let g = generate(&spec, &cfg, &dir.join("out.rs"));
    assert!(
        !g.status.success(),
        "a CHOOSE it cannot order was generated"
    );
    let err = String::from_utf8_lossy(&g.stderr);
    assert!(
        err.contains("ranging over a set of runtime values"),
        "unexpected refusal: {err}"
    );
}

#[test]
fn symmetry_over_map_values_stored_differently_is_refused() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("maps_sym_refuse");
    std::fs::create_dir_all(&dir).unwrap();
    let spec = dir.join("SymVals.tla");
    let cfg = dir.join("SymVals.cfg");
    // f[a]'s values range over 0..64 and f[b]'s over 1..65, so swapping a and b cannot move
    // a value's bits as they are
    std::fs::write(
        &spec,
        r"---- MODULE SymVals ----
EXTENDS Integers, TLC
CONSTANTS a, b
VARIABLE f
P(x, y) == [k \in {a, b} |-> IF k = a THEN x ELSE y]
Init == f \in {P([i \in {0} |-> 1], [i \in {0} |-> 2]), P([i \in {0} |-> 2], [i \in {0} |-> 1]),
               P([i \in {0, 1} |-> 0], [i \in {0, 1} |-> 65]), P([i \in {1} |-> 64], [i \in {1} |-> 1])}
Next == UNCHANGED f
Sym == Permutations({a, b})
====
",
    )
    .unwrap();
    std::fs::write(
        &cfg,
        "CONSTANTS a = a\n b = b\nINIT Init\nNEXT Next\nSYMMETRY Sym\n",
    )
    .unwrap();
    let g = generate(&spec, &cfg, &dir.join("out.rs"));
    assert!(
        !g.status.success(),
        "a symmetry it cannot apply was generated"
    );
    let err = String::from_utf8_lossy(&g.stderr);
    assert!(
        err.contains("f[a]: its values' type differs from its symmetric image's"),
        "unexpected refusal: {err}"
    );
}

#[test]
fn quantifier_errors_over_runtime_members_are_staged_apart() {
    // which member TLC reaches first is unknown, so an error a deciding member may
    // pre-empt stops the run as an overflow, and one no member pre-empts is TLC's error
    let src = generate_and_build("MapQuant.tla", "MapQuantOrder.cfg");
    assert!(src.contains("pub const INVARIANT_NAMES"));
    assert!(src.contains("Order"));
}

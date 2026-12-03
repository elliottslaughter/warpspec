//! The checked-in models (model/gen) compiled with Cranelift: every one compiles, and those
//! that fit in memory search to TLC's counts through the in-crate BFS

use std::path::{Path, PathBuf};

use warpspec_cranelift::bfs::{self, Counts, Stop};
use warpspec_cranelift::{CompiledModel, StateBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn model(name: &str) -> String {
    std::fs::read_to_string(root().join(format!("model/gen/{name}.rs"))).expect("read the model")
}

fn compile(name: &str) -> CompiledModel {
    CompiledModel::from_source_skipping_pruned_checks(&model(name))
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn check(name: &str, want: (u64, u64, u64)) {
    let m = compile(name);
    let start = std::time::Instant::now();
    let got = bfs::search(&m);
    eprintln!(
        "{name}: compile {:.1} ms, search {:.3} s, {got:?}",
        m.compile_time().as_secs_f64() * 1e3,
        start.elapsed().as_secs_f64()
    );
    let (distinct, generated, depth) = want;
    assert_eq!(
        got,
        Counts {
            distinct,
            generated,
            depth,
            stop: None
        },
        "{name}"
    );
}

#[test]
fn every_model_compiles() {
    let mut names: Vec<String> = std::fs::read_dir(root().join("model/gen"))
        .expect("model/gen")
        .filter_map(|e| Some(e.ok()?.path().file_stem()?.to_string_lossy().into_owned()))
        .collect();
    names.sort();
    assert!(names.len() >= 38, "{names:?}");
    let mut failed = Vec::new();
    for name in &names {
        match CompiledModel::from_source_skipping_pruned_checks(&model(name)) {
            Ok(m) => eprintln!("{name}: {:.1} ms", m.compile_time().as_secs_f64() * 1e3),
            Err(e) => failed.push(format!("{name}: {e}")),
        }
    }
    assert!(
        failed.is_empty(),
        "{} of {} failed:\n{}",
        failed.len(),
        names.len(),
        failed.join("\n")
    );
}

#[test]
fn ewd998big_n2_matches_tlc() {
    check("ewd998big_n2", (16_354, 83_308, 35));
}

#[test]
fn lm_c6_matches_tlc() {
    check("lm_c6", (724_274, 2_729_079, 61));
}

#[test]
fn ewd998_n3_matches_tlc() {
    check("ewd998_n3", (1_520_618, 11_238_019, 59));
}

#[test]
fn lm_n4c3_matches_tlc() {
    check("lm_n4c3", (955_798, 7_302_151, 33));
}

#[test]
fn lm_c7_matches_tlc() {
    check("lm_c7", (1_528_797, 5_694_623, 67));
}

#[test]
fn pc_r2_matches_tlc() {
    check("pc_r2", (1_321_761, 16_959_159, 28));
}

#[test]
fn lm_c8_matches_tlc() {
    check("lm_c8", (2_763_329, 10_216_216, 72));
}

#[test]
fn kvs_small_matches_tlc() {
    check("kvs_small", (3_409_605, 56_349_379, 23));
}

#[test]
#[ignore = "4.5M states; run with --release -- --ignored"]
fn lm_c9_matches_tlc() {
    check("lm_c9", (4_508_936, 16_590_792, 80));
}

#[test]
#[ignore = "6.9M states; run with --release -- --ignored"]
fn lm_c10_matches_tlc() {
    check("lm_c10", (6_859_761, 25_165_148, 89));
}

#[test]
#[ignore = "21M states; run with --release -- --ignored"]
fn pc_a4_matches_tlc() {
    check("pc_a4", (21_180_165, 299_056_063, 34));
}

#[test]
#[ignore = "17M states; run with --release -- --ignored"]
fn kvs_medium_matches_tlc() {
    check("kvs_medium", (17_220_672, 365_609_473, 22));
}

#[rustfmt::skip]
#[path = "../../model/gen/trace_deadlock.rs"]
mod trace_deadlock;
#[rustfmt::skip]
#[path = "../../model/gen/trace_diehard.rs"]
mod trace_diehard;
#[rustfmt::skip]
#[path = "../../model/gen/trace_twoinv.rs"]
mod trace_twoinv;

/// The same model file compiled by rustc, behind the BFS's `Model`
macro_rules! rustc_model {
    ($m:ident) => {{
        struct R;

        impl bfs::Model for R {
            fn words(&self) -> usize {
                $m::W
            }

            fn init(&self) -> &[u64] {
                $m::INIT.as_flattened()
            }

            fn init_generated(&self) -> u64 {
                $m::INIT_GENERATED
            }

            fn check_deadlock(&self) -> bool {
                $m::CHECK_DEADLOCK
            }

            fn successors(&self, s: &[u64], out: &mut StateBuf) -> u32 {
                struct K<'a>(&'a mut StateBuf);
                impl $m::Sink for K<'_> {
                    fn generated(&mut self) {
                        self.0.generated();
                    }
                    fn emit(&mut self, s: &$m::State) {
                        self.0.push(s);
                    }
                    fn overflow(&mut self) {
                        self.0.overflow();
                    }
                    // the JIT build has no pruned event, as a model library has none, so the rustc
                    // build it is compared with skips those checks too
                    const PRUNED: bool = false;
                    fn pruned(&mut self, _: u32) {}
                }
                $m::successors(s.try_into().expect("a state"), &$m::Params, &mut K(out))
            }

            fn invariants_hold(&self, s: &[u64]) -> u32 {
                $m::invariants_hold(s.try_into().expect("a state"), &$m::Params)
            }

            fn fingerprint(&self, s: &[u64]) -> u64 {
                $m::fingerprint(s.try_into().expect("a state"))
            }
        }
        R
    }};
}

/// Searches the Cranelift build of `name` to a stop, which must be `want` and reached at
/// the counts the rustc build stops at
fn check_verdict(name: &str, rustc: &dyn bfs::Model, want: Stop) {
    let got = bfs::search(&compile(name));
    eprintln!("{name}: {got:?}");
    assert_eq!(got.stop, Some(want), "{name}");
    assert_eq!(got, bfs::search(rustc), "{name}");
}

#[test]
fn deadlock_is_found() {
    check_verdict(
        "trace_deadlock",
        &rustc_model!(trace_deadlock),
        Stop::Deadlock,
    );
}

#[test]
fn violated_invariant_is_found() {
    // the 1-based index into INVARIANT_NAMES of the first invariant that fails
    let not_solved = 1 + trace_diehard::INVARIANT_NAMES
        .iter()
        .position(|&n| n == "NotSolved")
        .expect("NotSolved") as u32;
    check_verdict(
        "trace_diehard",
        &rustc_model!(trace_diehard),
        Stop::Invariant(not_solved),
    );
    let first = bfs::search(&rustc_model!(trace_twoinv)).stop;
    assert!(
        matches!(first, Some(Stop::Invariant(c)) if c != 0),
        "{first:?}"
    );
    check_verdict(
        "trace_twoinv",
        &rustc_model!(trace_twoinv),
        first.expect("a stop"),
    );
}

/// A model that checks the states its CONSTRAINT prunes is refused, since its lowering drops
/// those checks and a search on the code would pass the violation TLC finds on pruned x = 4;
/// the count-only variant compiles it, and a model without such checks compiles either way
#[test]
fn pruned_state_checks_are_refused() {
    let err = CompiledModel::from_source(&model("trace_pruned"))
        .err()
        .expect("pruned checks refused");
    assert_eq!(err.item, "module");
    assert!(
        err.reason.contains("which the Cranelift lowering skips"),
        "{err}"
    );
    let module = warpspec_lir::lower(&model("trace_pruned")).expect("lowers");
    assert!(CompiledModel::compile(&module).is_err());
    assert!(CompiledModel::compile_skipping_pruned_checks(&module).is_ok());
    assert!(CompiledModel::from_source(&model("trace_diehard")).is_ok());
}

//! Cranelift's `traced_successors`, `overflow_slot` and `overflow_fault` against the generated
//! Rust model's `trace::successors` and `trace::overflows` on every reachable state: the same
//! slots and successors, in the same order, and the same first overflowing slot and its fault

use std::collections::{HashSet, VecDeque};

use warpspec_cranelift::TracedModel;

#[rustfmt::skip]
#[path = "../../model/gen/ewd998_n3.rs"]
mod ewd998_n3;
#[rustfmt::skip]
#[path = "../../model/gen/trace_missionaries.rs"]
mod trace_missionaries;
#[rustfmt::skip]
#[path = "../../model/gen/trace_hanoi.rs"]
mod trace_hanoi;
#[rustfmt::skip]
#[path = "../../model/gen/trace_overflow.rs"]
mod trace_overflow;

type Edges = Vec<(u32, Vec<u64>)>;

/// Walks the states `rust` reaches from `init` (up to `limit`), comparing each state's
/// traced successors and first overflowing slot under both builds; returns the states
/// compared
fn compare(
    name: &str,
    init: &[Vec<u64>],
    limit: usize,
    rust: impl Fn(&[u64]) -> (Edges, Option<(u32, u32)>),
) -> usize {
    let src = std::fs::read_to_string(format!(
        "{}/../model/gen/{name}.rs",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("read the model");
    let m = warpspec_lir::lower(&src).unwrap_or_else(|e| panic!("{name}: {e}"));
    let traced = TracedModel::compile(&m).unwrap_or_else(|e| panic!("{name}: {e}"));
    let mut seen: HashSet<Vec<u64>> = init.iter().cloned().collect();
    let mut queue: VecDeque<Vec<u64>> = init.iter().cloned().collect();
    let mut compared = 0;
    while let Some(s) = queue.pop_front() {
        let (want, overflow) = rust(&s);
        let mut got = Edges::new();
        traced.traced_successors(&s, &mut |k, t| got.push((k, t.to_vec())));
        assert_eq!(got, want, "{name}: state {s:x?}");
        assert_eq!(
            traced.overflow_slot(&s),
            overflow.map(|(k, _)| k),
            "{name}: state {s:x?}"
        );
        assert_eq!(
            traced.overflow_fault(&s),
            overflow.map(|(_, f)| f),
            "{name}: state {s:x?}"
        );
        compared += 1;
        for (_, t) in want {
            if seen.len() < limit && seen.insert(t.clone()) {
                queue.push_back(t);
            }
        }
    }
    compared
}

macro_rules! rust_edges {
    ($m:ident) => {
        |s: &[u64]| -> (Edges, Option<(u32, u32)>) {
            let st: $m::State = s.try_into().expect("a state");
            let mut out = Edges::new();
            $m::trace::successors(&st, |k, t| out.push((k, t.to_vec())));
            let mut first = None;
            $m::trace::overflows(&st, |k, f| {
                first.get_or_insert((k, f));
            });
            (out, first)
        }
    };
}

#[test]
fn plain_slots_match_rustc() {
    let init: Vec<Vec<u64>> = ewd998_n3::INIT.iter().map(|s| s.to_vec()).collect();
    let n = compare("ewd998_n3", &init, 5000, rust_edges!(ewd998_n3));
    assert!(n >= 5000, "compared {n} states");
    let init: Vec<Vec<u64>> = trace_hanoi::INIT.iter().map(|s| s.to_vec()).collect();
    let n = compare("trace_hanoi", &init, 5000, rust_edges!(trace_hanoi));
    assert!(n > 10, "compared {n} states");
}

#[test]
fn cursor_slots_match_rustc() {
    let init: Vec<Vec<u64>> = trace_missionaries::INIT
        .iter()
        .map(|s| s.to_vec())
        .collect();
    let n = compare(
        "trace_missionaries",
        &init,
        5000,
        rust_edges!(trace_missionaries),
    );
    assert!(n > 10, "compared {n} states");
}

/// TraceOverflow's Div divides by zero once x = 2, the overflow whose action the trace names
#[test]
fn overflow_slot_matches_rustc() {
    let init: Vec<Vec<u64>> = trace_overflow::INIT.iter().map(|s| s.to_vec()).collect();
    let n = compare("trace_overflow", &init, 100, rust_edges!(trace_overflow));
    assert_eq!(n, 4, "x = 0 to 3");
    let m = warpspec_lir::lower(include_str!("../../model/gen/trace_overflow.rs")).expect("lower");
    let traced = TracedModel::compile(&m).expect("compile");
    let names = trace_overflow::SLOT_NAMES;
    let at = |x: u64| traced.overflow_slot(&[x]).map(|k| names[k as usize]);
    assert_eq!((at(0), at(1), at(2)), (None, None, Some("Div")));
    // a division by zero is an error TLC raises, not a value outside the encoding
    assert_eq!(
        traced.overflow_fault(&[2]),
        Some(trace_overflow::FAULT_EVAL)
    );
}

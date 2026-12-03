//! `Tail` and `SubSeq` on constant sequences, end to end against TLC's verdicts: TLC fails
//! evaluating `Tail(<<>>)` and a nonempty `SubSeq` range outside `1..Len(s)` where it is
//! reached, so a reached one stops the run (exit 75 in an action, 76 in an invariant, 10 in an
//! ASSUME) while one in a branch never taken leaves the spec passing

#[path = "support/harness.rs"]
mod harness;

use harness::{json, run};

/// Writes a one-variable spec counting x from 0 to 2 with `next` conjoined to its step and
/// `inv` as its invariant, after `head` (such as an ASSUME), then checks it on the CPU
fn check(name: &str, head: &str, next: &str, inv: &str) -> (Option<i32>, serde_json::Value) {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let spec = format!(
        "---- MODULE {name} ----\nEXTENDS Integers, Sequences\nVARIABLE x\n{head}\nInit == x = 0\nNext == x < 2 /\\ x' = x + 1 /\\ {next}\nInv == {inv}\n====\n"
    );
    std::fs::write(dir.path().join(format!("{name}.tla")), spec).expect("write spec");
    std::fs::write(
        dir.path().join(format!("{name}.cfg")),
        "INIT Init\nNEXT Next\nINVARIANT Inv\nCHECK_DEADLOCK FALSE\n",
    )
    .expect("write cfg");
    let path = dir.path().join(format!("{name}.tla"));
    let out = run(&[
        "check",
        path.to_str().expect("utf-8 path"),
        "--cpu",
        "--json",
    ]);
    (out.status.code(), json(&out))
}

#[test]
fn reached_tail_of_empty_and_out_of_range_subseq_fail_as_in_tlc() {
    // each fails in TLC with "Attempted to apply Tail to the empty sequence" or SubSeq's
    // domain error on the first step
    for (name, next) in [
        ("TailNext", "Tail(<<>>) = <<>>"),
        ("SubSeqLow", "SubSeq(<<1, 2>>, 0, 1) = <<1>>"),
        ("SubSeqHigh", "SubSeq(<<1, 2>>, 1, 3) = <<1, 2>>"),
        ("SubSeqOfEmpty", "SubSeq(<<>>, 1, 1) = <<>>"),
    ] {
        let (code, v) = check(name, "", next, "TRUE");
        assert_eq!(code, Some(75), "{name}: {v}");
        assert_eq!(v["result"], "error", "{name}: {v}");
        assert_eq!(v["error"]["action"], "Next", "{name}: {v}");
        assert_eq!(v["trace"].as_array().map(Vec::len), Some(1), "{name}: {v}");
    }

    // TLC: "Error evaluating invariant Inv" once x = 1, exit 76
    let (code, v) = check("TailInv", "", "TRUE", "x = 1 => Len(Tail(<<>>)) = 0");
    assert_eq!(code, Some(76), "{v}");
    assert_eq!(v["error"]["kind"], "evaluation", "{v}");
    assert_eq!(v["error"]["invariant"], "Inv", "{v}");

    // TLC evaluates an ASSUME before any state and stops on its error, exit 10 here as there
    for (name, assume) in [
        ("TailAssume", "ASSUME Tail(<<>>) = <<>>"),
        ("SubSeqAssume", "ASSUME SubSeq(<<1>>, 1, 2) = <<1>>"),
    ] {
        let (code, v) = check(name, assume, "TRUE", "TRUE");
        assert_eq!(code, Some(10), "{name}: {v}");
    }
}

#[test]
fn valid_and_unreached_tail_and_subseq_pass_as_in_tlc() {
    // TLC passes both with 3 distinct states: an empty SubSeq range is <<>> whatever its
    // bounds, and an IF branch never taken is never evaluated
    let (code, v) = check(
        "SeqValid",
        "",
        "Tail(<<x, 1>>) = <<1>>",
        "SubSeq(<<>>, 1, 0) = <<>> /\\ SubSeq(<<1, 2>>, 2, 1) = <<>> /\\ SubSeq(<<1>>, 0, -1) = <<>> /\\ SubSeq(<<1, 2, 3>>, 2, 3) = <<2, 3>> /\\ Tail(<<1, 2>>) = <<2>>",
    );
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["stats"]["distinct"], 3, "{v}");

    let (code, v) = check(
        "SeqUnreached",
        "",
        "(IF x = 99 THEN Tail(<<>>) ELSE <<>>) = <<>> /\\ (IF x = 99 THEN SubSeq(<<1>>, 1, 5) ELSE <<>>) = <<>>",
        "IF x = 99 THEN Len(Tail(<<>>)) = 0 /\\ Tail([i \\in 2..3 |-> i]) = <<3>> ELSE TRUE",
    );
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["result"], "ok", "{v}");
    assert_eq!(v["stats"]["distinct"], 3, "{v}");
}

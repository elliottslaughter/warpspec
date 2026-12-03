# `fuzz diff` campaign diff-2026-12-03

The first full campaign of `cargo xtask fuzz diff`. It ran 1,000 generated specs through TLC and warpspec in every check, minimized every mismatch, and found four warpspec bugs, two of them soundness bugs. See [docs/fuzzing.md](../../../docs/fuzzing.md#generated-campaigns-fuzz-diff) for how specs are generated, compared and minimized.

## Setup

- **Command:** `cargo xtask fuzz diff --count 1000 --seed 20261203 --jobs 8 --minimize-budget 150`, built with xtask's `jit` feature
- **Checks:** `bfs`, `threads`, `compact`, `continue`, `dfid` and `jit`
- **TLC:** `tla2tools.jar` from tlaplus v1.8.0, the jar the nightly workflow pins, run with `-workers 1`
- **warpspec:** a release build of master `5548c9a`. The branch changes only `xtask/`, docs and workflows, so the build is the same
- **Machine:** Apple M4 Pro, macOS
- **Duration:** 11,184 s (3 h 6 min), 7:24 to 10:30 AM CT

## Results

| Class | Specs |
|---|---:|
| `agree` | 754 |
| `mismatch` | 89 |
| `deviation/constraint_order` | 29 |
| unanswered: `refused` | 80 |
| unanswered: `encoding` (a successor outside the encoding) | 45 |
| unanswered: `timeout` (warpspec, 240 s) | 3 |
| **Total** | **1,000** |

A spec's class is its worst check's: any mismatch makes it a mismatch. The results for each check:

| Check | Agree | Mismatch | Deviation | Refused | Encoding | Init encoding | JIT unanswered | Timeout |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `bfs` | 815 | 38 | 19 | 80 | 45 | (in mismatch) | | 3 |
| `threads` | 840 | 0 | | 80 | 45 | 32 | | 3 |
| `compact` | 840 | 0 | | 80 | 45 | 32 | | 3 |
| `continue` | 726 | 57 | 29 | 80 | 76 | 32 | | |
| `dfid` | 818 | 6 | 19 | 80 | 45 | 32 | | |
| `jit` | 838 | 0 | | 80 | 47 | | 35 | |

`threads`, `compact` and `jit` compare against warpspec's own `bfs` and found no disagreement. The 35 JIT-unanswered specs use constructs the Cranelift lowering does not cover yet. The commonest refusals are an invariant that may fail on an initial state the CONSTRAINT prunes (53 specs), `SelectSeq` of a literal sequence with a runtime test (9), and `\o` of sequences with different element types (9). `summary.json` lists them all under `top_unanswered_bfs`.

The 89 mismatches have four causes. Every mismatch was minimized; the reproducers are in `mismatches/`. Each cause also has a hand-reduced reproducer in `bugs/`, checked against TLC 1.8.0 and this warpspec build:

| Bug | Specs | Kind | Reproducer |
|---|---:|---|---|
| B1. `--continue` checks only the first failing invariant of an initial state | 51 | missed violations | `bugs/ContinueAll` |
| B2. An Init value outside an encoding inferred from an invariant stops the check | 32 | lost verdict | `bugs/InitRange` |
| B3. `\div` by a negative divisor rounds the wrong way | 5 | **soundness** | `bugs/NegDiv` |
| B4. `(-c) + (IF …)` is evaluated as `-(c + IF …)` | 1 | **soundness** | `bugs/NegIfSum` |

### B1. `--continue` and the initial state's invariants

Under `--continue`, warpspec reports only the first invariant in the cfg's order that fails in an initial state, where TLC's `-continue` reports every one. `bugs/ContinueAll` has one initial state that violates `Inv1` and `Inv2`: TLC reports both, warpspec only `Inv1`. In 50 of the 51 specs warpspec misses the second invariant entirely. In spec 612 it finds that invariant again one step later, so its shortest trace is 2 states instead of TLC's 1. The `--continue` entry in CHANGELOG.md and [architecture.md](../../../docs/architecture.md#continuing-past-violations) say per-invariant counts match TLC's `-continue`. That holds past the initial states but not for them.

### B2. Encodings inferred from invariants exclude Init's values

warpspec narrows a variable's encoding with bounds read from invariants (`lo_e: Invariant(...)` in its message). When Init assigns a value that one of those invariants rejects, the check stops with `initial value … does not fit …` instead of reporting the violated invariant TLC reports. In `bugs/InitRange`, `Init == i = -1` and `Inv == i > 0` give the encoding `1..32` with the `Bounds` CONSTRAINT. Without the CONSTRAINT, warpspec reports the violation. Spec 991 needs no CONSTRAINT: `Len(s1) <= 0` caps a sequence that Init sets to `<<0>>`. Some specs show the same stop through a record field or a function application. 31 of the 32 specs have a CONSTRAINT.

### B3. `\div` with a negative divisor

TLC's `\div` floors the quotient. warpspec gives the Euclidean quotient, which differs when the divisor is negative and the division is inexact: `1 \div (-2)` is -1 in TLC and 0 in warpspec, and `(-1) \div (-2)` is 0 in TLC and 1 in warpspec. `bugs/NegDiv` passes in TLC with 7 states, and warpspec reports `Inv` violated at `x = -3`. In the campaign the wrong quotient produced false violations (spec 212), missed violations (57) and wrong state counts (524, 733, 935).

### B4. A negative constant plus an IF negates the sum

In `bugs/NegIfSum`, `b` is FALSE, so `(-1) + (IF b THEN x ELSE -2)` is -3 in every state:

- `NegIfSum.cfg` checks `Inv == 0 < (-1) + (IF b THEN x ELSE -2)`. TLC reports the violation in the initial state, and warpspec passes with 3 states.
- `NegIfSumExact.cfg` checks `Exact == (-1) + (IF b THEN x ELSE -2) = -3`. TLC passes, and warpspec reports `Exact` violated.

warpspec evaluates `(-c) + (IF b THEN x ELSE k)` as `-(c + (IF b THEN x ELSE k))`, despite the parentheses around `-c`. With `b` FALSE the sum is `-(1 + -2) = 1`, and with `b` TRUE and `x = 2` it is `-(1 + 2) = -3` where TLC has 1. `(-5) + …` gives -7 where TLC has -3. The commuted sum `(IF …) + (-1)` and a positive constant evaluate correctly. The variant `(-1) + (IF b THEN 0 ELSE -2)`, with constants in both branches, also gives wrong answers, but not the negated sum. Which stage drops the negation's scope (parser, generator or lowering) is unconfirmed. In the campaign (spec 694) the violated init state was also a deadlock. With `CHECK_DEADLOCK TRUE` warpspec reported the deadlock, and with it off it passed.

## Other observations

- **JIT stack depth.** Spec 7 has deeply nested IFs. Its Cranelift JIT run overflowed the 2 MiB stack of a rayon worker thread, which aborted an earlier run of this campaign. The campaign then ran the JIT check in a child process with a main thread's 8 MiB stack, and spec 7 agrees. `fuzz diff` now runs `warpspec check --cpu-backend jit` as its own process. It is unconfirmed whether the overflow is in compilation or in the search.
- **Minimizer drift.** The minimizer keeps the check, the field and the kinds of verdict, not the values. Spec 612's original differed on `Inv2`'s shortest trace, and it shrank to B1's missing invariant. That is the same cause, as its original shows.

## Files

- `summary.json`: totals, results per check, feature counts, the commonest unanswered reasons, and every mismatch
- `specs.tsv`: one row per spec, with its seed, class, per-check results, features and reproducers
- `mismatches/<seed>-<index>-<check>-<field>/`: the minimized `Fuzz.tla` and `Fuzz.cfg`, the generated spec under `original/`, the folded spec TLC checked under `folded/` when a CONSTRAINT took part, and `repro.json`
- `bugs/`: the hand-reduced reproducers above

To reproduce one spec: `cargo xtask fuzz diff --seed 20261203 --only <index> --keep-work --out <dir>`.

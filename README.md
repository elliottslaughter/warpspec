# tla-gpu-model-checker

A prototype explicit-state model checker for TLA+ that runs breadth-first search on an NVIDIA GPU and on all cores of a CPU. A generator (`gen/`) reads a TLA+ spec and its TLC config and compiles them to straight-line Rust over packed 64-bit words. The same generated model is built for the CPU and, through [cuda-oxide](https://github.com/NVIDIA/cuda-rust), compiled to PTX for the GPU. Correctness is gated on exact parity with TLC v1.8.0: the same distinct-state count, generated-state count and search depth. Constructs the generator can't lower stop generation with an error; they never produce a wrong count.

This is research code. It checks safety properties only, and it lowers 76 of the 191 exhaustive models in [tlaplus/Examples](https://github.com/tlaplus/Examples). See [Current limitations](#current-limitations).

## Results

Hardware: one NVIDIA RTX 5090 (32 GB) and an Intel Core Ultra 7 270K Plus (24 cores, 56 GB RAM). The TLC baseline is v1.8.0 with 24 workers. CPU and GPU times are search time after setup (allocation and module load excluded). TLC times are its reported total.

| Model | Distinct states | Generated | Depth | TLC, 24 workers | CPU, 24 threads | GPU |
|---|---:|---:|---:|---:|---:|---:|
| EWD998, N = 4 | 248,006,200 | 2,696,907,118 | 104 | 401.5 s | 5.93 s | 0.121 s |
| LamportMutex, N = 4, maxClock = 5 | 561,679,480 | 4,003,020,830 | 65 | 1,824 s | 16.55 s | 0.473 s |
| PaxosCommit, RM = 2, 4 acceptors | 21,180,165 | 299,056,063 | 34 | 101 s | 0.717 s | 0.018 s |
| PaxosCommit, RM = 3, 3 acceptors | 1,357,590,081 | 25,802,622,634 | 41 | 4 h 40 min | 74.9 s | 3.65 s |
| KeyValueStore `MCKVSSafetyLarge` (SYMMETRY) | 594,616,815 | 13,385,471,536 | 30 | not run (1) | not run (2) | 3.93 s |
| EWD998, N = 4, pending ≤ 5, compact visited set | 2,127,805,446 | 23,823,264,566 | 136 | not run (3) | not run (2) | 3.91 s |

1. `MCKVSSafetyLarge` is a tlaplus/Examples model whose manifest records a successful 7 h 16 min TLC run but no state counts. Its counts here come from repeated GPU runs, in separate jobs, that agree. The same spec matches TLC exactly on `MCKVSSafetySmall`, and on `MCKVSSafetyMedium`, which uses the same SYMMETRY over two transaction ids instead of three.
2. It does not fit the CPU checker's default fingerprint table, and the compact-set CPU run needs more RAM than was available on the shared machine.
3. Checked against an independently hand-written GPU model of the same spec, not against TLC. The same configuration with tighter bounds (1,566,720,292 states) matches TLC exactly.

The last row uses the compact visited set at 0.9 load: 5.93 bytes a state for an exact 64-bit fingerprint set, 12.6 GB for 2.13 B states. CPU and GPU times are medians of 2 to 6 runs, and TLC times are single runs. On these models the GPU runs the same generated code 20 to 49 times faster than the 24-core CPU build. Raw JSON for every run is in `results/`, and TLC's logs are in `results/tlc/`.

## How it works

- **State layout.** The generator takes each variable's type from TypeOK-style `x \in S` invariant conjuncts and tightens integer ranges from CONSTRAINT and invariant bounds. Bounded integers, enums, Booleans, bitsets over finite universes and bounded sequences are packed first-fit into a few `u64` words. For example, PaxosCommit's `msgs \in SUBSET Message` becomes a 215-bit set.
- **Staged evaluation.** Constants and constant-level definitions are folded at generation time. What remains of each action becomes branch-light Rust over the state words.
- **One emit site.** `Next` is unrolled into slots following TLC's forking rules (`\/`, `\E`, `x' \in S`, IF and CASE fork; a primeless fork becomes a guard plus a multiplicity, so generated counts match TLC's). Each state computes an enabled-action bitmask. A loop then runs one builder per set bit and sends every successor through a single fingerprint-insert-append site. The obvious design, with an emit at every action, was instruction-cache bound on the GPU and 7× slower on LamportMutex.
- **Visited set.** There are two exact 64-bit fingerprint sets: an open-addressed table of 8-byte slots, and a compact table of 64-byte buckets. The compact table stores each fingerprint as a remainder plus 4 placement bits, 40 bits an entry at 2^28 buckets or more. Each BFS level is expanded, filtered against the set and then inserted, so inserts take no locks. A full table stops the run rather than dropping states.
- **SYMMETRY.** The cfg's permutations are closed into a group, as TLC does, and `fingerprint` hashes the least image of each state, so distinct counts are TLC's orbit counts.

## Quickstart (CPU, no GPU required)

Needs a Rust toolchain of 1.88 or newer and a C compiler (tla-mc pulls in mimalloc). Each run uses about 1 GiB for its fingerprint table.

```bash
git clone https://github.com/praveenperera/tla-gpu-model-checker
cd tla-gpu-model-checker

# check the committed generated models; each prints one JSON line
cargo run --release --manifest-path host/Cargo.toml -- gen-cpu-bfs --model ewd998_n3 --threads 8
cargo run --release --manifest-path host/Cargo.toml -- gen-cpu-bfs --model lm_c6 --threads 8

# regenerate PaxosCommit from the spec, confirm it is unchanged, and check it
(cd specs/paxos_commit && cargo run --release --manifest-path ../../gen/Cargo.toml -- \
  PaxosCommit.tla PaxosCommit.cfg ../../model/gen/pc_r2.rs) && git diff --exit-code model/gen
cargo run --release --manifest-path host/Cargo.toml -- gen-cpu-bfs --model pc_r2 --threads 8
```

Expected counts, which equal TLC's (`generated_all` is TLC's "states generated"):

| Model | `distinct` | `generated_all` | `depth` | Reference |
|---|---:|---:|---:|---|
| `ewd998_n3` (EWD998, N = 3) | 1,520,618 | 11,238,019 | 59 | `results/tlc/ewd998-n3-w8.log` |
| `lm_c6` (Examples `MCLamportMutex.cfg`) | 724,274 | 2,729,079 | 61 | `results/tlc/lm-c6-w24.log` |
| `pc_r2` (Examples `PaxosCommit.cfg`) | 1,321,761 | 16,959,159 | 28 | tlaplus/Examples manifest |

`--inline` runs the ablation with an emit at every action, and `--compact <buckets>` uses the compact visited set. `cargo run --release --manifest-path host/Cargo.toml -- help` lists the other commands. Specs that EXTEND CommunityModules (EWD998, for example) need `--lib <CommunityModules>/modules` when regenerating. `scripts/gen_models.sh` regenerates every model in `model/gen/`.

## GPU

The PTX is committed (`kernels/ptx/tla_gpu.sm_120.ptx`, built for sm_120, the RTX 50 series), so the GPU host builds without the kernel toolchain:

```bash
cargo run --release --manifest-path host/Cargo.toml --features gpu -- gen-gpu-bfs --model lm_c6
```

This needs an NVIDIA driver with CUDA 12.4 or newer. Rebuilding the PTX needs cuda-oxide at the pinned `NVIDIA/cuda-rust` revision, Rust 1.99.1 and a CUDA toolkit (`scripts/install-oxide.sh`, then `scripts/build-ptx.sh`). The GPU has been tested only on an RTX 5090.

To check the Examples corpus models on a GPU, build a bundle on any CPU machine with cuda-oxide installed, then run it on the GPU machine. The bundle holds every corpus model whose CPU run matched TLC and whose generated code is at most 1 MB, plus the `model/gen` models. Only the run needs the GPU:

```bash
scripts/gpu_verify.py build            # writes ~/.cache/tla-gpu/gpu-verify.tgz
# on the GPU machine, after unpacking it:
gpu-verify/gpu_verify.py run           # each corpus model against TLC, then the scripts/gpu-run.sh gates
```

## Current limitations

- **Coverage.** With liveness skipped, the generator lowers 111 of the 191 exhaustive models in tlaplus/Examples at `ca16805` (tla-mc lowers 124). Of those 111, 87 match TLC's distinct, generated and depth counts exactly (46 of them for safety only, since their liveness properties are skipped) and 9 stop at the same violation TLC reports. Another 11 finish where TLC's manifest records success but no counts. That leaves 4: `MCKVSSafetyLarge` ran past the CPU sweep's time limit (the GPU row above), SimplifiedFastPaxos's 13.6 MB generated model did not compile within 40 minutes, `c1cs` has no TLC result, and one model fails a liveness property under TLC, which this checker can't test. Where a manifest's depth came from a multi-worker TLC run, the reference is a single-worker TLC v1.8.0 log in `results/tlc/examples/` (`scripts/tlc_examples_oracle.py`). The other 80 are refused at their first unsupported construct. The most common causes are variables with no TypeOK type whose Init gives no usable shape (21), configs with no SPECIFICATION or INIT/NEXT (10), modules it doesn't load (TLCExt, Randomization), parser gaps such as `\cdot` and parameterized INSTANCE, and VIEW. See `results/gen/sweep.tsv` and `results/gen/sweep-check.tsv`.
- **Types come from TypeOK or Init.** There is no SANY front end. tla-mc's parser reads the spec. A variable takes its type from a `v \in S` invariant conjunct; failing that, from its Init values, widened by the values Next assigns until they stop growing. Variables that start as empty functions or sequences, or range over `Nat` or `Seq(S)`, still need a TypeOK-style bound. Integers without a bound get a fixed number of bits (`--int-bits`) and a runtime overflow check.
- **Safety only.** Invariants and `[]P` properties are checked. Liveness and fairness are refused unless `--skip-liveness` is given, and then they are not checked. ACTION_CONSTRAINT prunes a transition after it is generated, as TLC does. VIEW is refused.
- **No error traces.** A violation reports the failing invariant, but not a TLC-style counterexample trace.
- **Memory.** The visited set and frontier must fit in VRAM (or in RAM on the CPU). There is no host-memory or disk spill tier yet, and 2.13 B states is the largest model checked so far.
- **Fingerprints.** Single-word states are stored exactly. Wider states use a 64-bit hash, as TLC does, so a hash collision could hide a state, and the collision odds are not reported yet.
- **Errors TLC would raise.** An `Assert` that fails, a value outside its encoding, or a function applied outside its domain stops the run. Inside an invariant, such a failure is reported as an invariant violation rather than as TLC's error message. Inside an action, it is checked only when the action's guards hold, so TLC could report an error in a conjunct that comes before a false guard where this checker reports none. The counts of a spec that TLC checks without error are unaffected.
- **Failure mode.** Unsupported constructs, overflowing encodings and full tables stop the run with an error. Across every model checked against TLC so far, no count has differed silently.

## Layout

| Path | What |
|---|---|
| `gen/` | `tla-gpu-gen SPEC CFG OUT.rs`: spec and cfg to a `no_std` Rust model |
| `model/gen/` | Generated models (do not edit; `scripts/gen_models.sh` rewrites them) |
| `model/ewd998.rs`, `model/lamport.rs` | Hand-written models used as baselines for the generator |
| `model/cset.rs` | The compact visited set, shared by the CPU and GPU drivers |
| `host/` | CLI with CPU and GPU (`--features gpu`) BFS drivers; prints one JSON object per run |
| `kernels/` | cuda-oxide kernel crate and the committed PTX |
| `specs/` | Specs and configs from tlaplus/Examples, plus local configs and generator regression fixtures (`specs/regress/`) |
| `scripts/` | Benchmark, oracle and corpus-sweep scripts. They were written for the author's machine and GPU job queue; the TLC and tla-mc oracle scripts expect `tla2tools.jar` v1.8.0, CommunityModules and tla-mc in the gitignored `tools/` and `third_party/` |
| `results/` | Raw JSON, TLC logs and profiles behind the numbers above, exactly as recorded on the test machine |

## License

Copyright 2026 Praveen Perera. Licensed under the [Apache License, Version 2.0](LICENSE). Specs copied from tlaplus/Examples, the vendored `Bags.tla` and the cuda-rust code in the committed PTX keep their own licenses; see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

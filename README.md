# TLA+ GPU model checker spike

EWD998 and LamportMutex are each hand-compiled into one Rust successor function. Each is explored by a cuda-oxide GPU BFS and by a CPU BFS that uses the same visited set, and the counts are checked against TLC and tla-mc. EWD998 packs into one exact u64; LamportMutex packs into eight words with a 64-bit fingerprint, as the value-heavy kill test. `tla-gpu-gen` (`gen/`) compiles a spec and cfg into a model of the same shape, so the same drivers run models no one wrote by hand. Findings and numbers are in `~/code/research/gpu-kernels/tla-gpu-model-checker/`.

This repo was split out of `private-workbench/experiments/tla-gpu-model-checker/` with its history. Job specs in `jobs/` from before the move still name the old path.

## Layout

| Path | What |
|---|---|
| `model/ewd998.rs` | The `no_std` model: state packing, Init, successors, invariants. Both crates include it with `#[path]` |
| `model/lamport.rs` | The `no_std` LamportMutex model: 64-byte state layout, enabled-action mask, successors, invariants, fingerprint. `successors_inline` is the ablation with emit code at every action |
| `gen/` | `tla-gpu-gen SPEC.tla CFG.cfg OUT.rs [--int-bits N] [--lib DIR] [--skip-liveness]`: parses with tla-mc, folds the cfg's constants, infers types from TypeOK-style conjuncts (or, for a variable they miss, from Init's values, regenerating with wider enums and sets until Next stores nothing outside them) and bounds from CONSTRAINT and invariants (an unbounded int gets `--int-bits` of slack and an unbounded sequence the longest length one word holds, both with a runtime overflow stop; `Append` yields a sequence one slot longer while that still fits a word, so `IF Len(s) > L THEN Tail(s) ELSE s` stays in range, and storing it checks the variable's bound; an `IF` arm that is a sequence literal longer than the other arm's type widens it the same way, so a CONSTRAINT prunes that state as TLC does; a literal past one word, or a record or function on another domain where a sequence goes, stops the run with encoding overflow instead), packs leaves into words, and unrolls Next into slots by TLC's forking rules. It writes a `no_std` model with `INIT`, `enabled`, per-slot builders, one emit site, `invariants_hold` and `fingerprint`. A construct it can't lower stops generation with an error naming it, as does output over 16 MB. A cfg SYMMETRY set (`Permutations(S)`, unions of them, or listed permutations) is closed into its group as TLC does, and `fingerprint` hashes the least of each state's images, so counts are TLC's orbit counts. Permutations also rename model values inside described sets such as `SUBSET {a}`, and a field whose symmetric image is stored with a different encoding (bounds inferred per argument, say) is refused. A PROPERTY of the form `[]P`, P a state predicate, is checked as an invariant, as TLC does. Any other PROPERTY is refused unless `--skip-liveness` is given; then only safety is checked and the model header says so |
| `model/gen/` | Generated models, written by `scripts/gen_models.sh` (do not edit). `--int-bits` widens a range with an unbounded side after a run reports encoding overflow |
| `kernels/` | cuda-oxide kernel crate, pinned to `NVIDIA/cuda-rust` `main` at `8d82548`, toolchain 1.99.1. `ptx/` holds the committed PTX and ptxas output |
| `host/` | CLI with `cpu-bfs`, `gpu-bfs` (behind feature `gpu`) and `fp-bench` for EWD998, and `lm-cpu-bfs` and `lm-gpu-bfs` (`--inline` for the ablation) for LamportMutex, and `gen-cpu-bfs` and `gen-gpu-bfs --model <name>` for any generated model; `--compact <buckets>` keeps their visited set in the compact table instead of 8-byte slots, and on the GPU with `--compact`, `--candidates <states>` sizes the buffer of each level's candidates apart from the two `--frontier` buffers, which hold only the new states. `pcie-bench` times host-device copies. It prints one JSON object per run |
| `model/cset.rs` | The compact visited set both arms share: 64-byte buckets of exact 64-bit fingerprints stored as a remainder plus 4 placement bits, 40 bits each and 12 a bucket at >= 2^28 buckets (5.33 bytes a slot, about 5.9 a state at 0.9 load). Each level then runs in three phases, expand through an 8-byte level table, filter against the set, insert the new states, so inserts need no lock. A full set stops the run with `compact set full`, naming the depth and the load it reached, rather than miscount: 12-entry buckets have held 0.9 load (2.1B states at 5.93 bytes each), while the 9-entry buckets of small test tables fill anywhere from 0.90 to 0.94 |
| `specs/ewd998/` | EWD998 from tlaplus/Examples `ca16805` with safety-only configs, plus `MC_EWD998_big` with wider bounds: `BigConstraint` (1,566,720,292 states at N = 4) and `P5Constraint`, pending <= 5 (2,127,805,446) |
| `specs/lamport_mutex/` | LamportMutex from tlaplus/Examples `ca16805`, with `MC_c<k>.cfg` (N = 3) and `MC_n4_c<k>.cfg` (N = 4) for maxClock = k and MaxNat = k + 1 |
| `specs/paxos_commit/` | PaxosCommit and TCommit from tlaplus/Examples `ca16805`, with the Examples cfg (RM = 2) and `PaxosCommit_rm3.cfg` |
| `specs/kvs/` | KeyValueStore (snapshot isolation) from tlaplus/Examples `ca16805` with its three safety configs. The manifest records no counts for any of them; Small and Medium are checked against TLC runs in `results/tlc/` (TLC's depth for Medium is 22 with one worker but 23 with eight, so the 1-worker log is the oracle), and Large, which fills the CPU's 2^28-slot table, only against a repeat GPU run `MCKVSSafetyMediumNoSym.cfg` is Medium without its SYMMETRY, the control for the symmetry overhead A/B |
| `specs/sym/` | The SYMMETRY models from tlaplus/Examples `ca16805` that the generator lowers: Paxos/MCVoting, which permutes acceptors and values, and GermanProtocol's MCGermanData (nodes and data), MCGermanControl and MCGermanCMPWithMutex. They are generated as `voting`, `german_data`, `german_control` and `german_cmp`. SimplifiedFastPaxos's FastPaxos generates 13.6 MB of Rust, which the PTX build did not finish in 2 h, so it runs only in the CPU sweep |
| `specs/regress/` | Generator regression fixtures, each with TLC's counts in a `manifest.json` of the Examples format, which `scripts/sweep_check.py` checks with the corpus: `SelArm` selects between an `Append` and a longer literal that its CONSTRAINT prunes |
| `specs/ewd998-tlamc/` | The same spec with `Sum` rewritten as a recursive fold, because tla-mc 0.2.2 rejects CommunityModules' `MapThenFoldSet` |
| `scripts/audience/` | The 2026-11-07 scan of public TLA+ repos for model-checker time or size limits: `clone.sh`/`clone3.sh` fetch sparse clones into the gitignored `corpus/active/`, the analyzers read them as text only (no corpus code runs), `decisions.py` and `manual.py` hold the hand-checked verdicts, and `build.py`/`aggregate.py` merge them; intermediate JSON goes to the gitignored `_scratch/audience/`. The write-up and per-repo TSV are in `~/code/research/gpu-kernels/tla-gpu-model-checker/audience-scan-2026-11-07.*` |
| `scripts/scan_features.py` | Feature-usage scan of `corpus/examples` and `corpus/industrial` |
| `scripts/JfrSplit.java` | Splits a TLC JFR recording into evaluation, fingerprinting, FPSet and queue time. Run it with `java scripts/JfrSplit.java <file>` |
| `results/` | Raw JSON and logs. JFR files are gitignored |
| `jobs/` | GPU queue job specs. Their logs are gitignored |

`corpus/`, `tools/` and `third_party/` are gitignored, so they have to be fetched again:

- `corpus/examples` is tlaplus/Examples at `ca16805`.
- `corpus/industrial` holds 38 shallow clones, listed in `corpus/industrial/MANIFEST.tsv`.
- `tools/` holds `tla2tools.jar` v1.8.0, CommunityModules-deps, and `tlapm-lib/`, the 14 `.tla` modules of tlaplus/tlapm `library/` at `b91fb6c` (TLAPS, NaturalsInduction and the other proof modules some Examples specs EXTEND).
- `third_party/` holds tla-mc at `00c2ef6` and CommunityModules at `057f66c`.

## Running

CPU-only runs go through homebased tasks, and long ones (corpus sweeps, CPU arms) through `scripts/cpu-submit.sh`, which runs them in their own user scope at nice 10 so they don't hold the shared host's load up for timing jobs; sweeps use at most 8 threads. GPU work must go through the queue.

```bash
# TLC oracle: workers, spec, cfg, tag; writes results/tlc/<tag>.log
scripts/tlc_bench.sh 24 specs/ewd998/EWD998.tla EWD998_N4_safety.cfg ewd998-n4-w24
# same successor function on the CPU; writes results/cpu/<tag>.json
scripts/cpu_bench.sh ewd998-n4-t24 --n 4 --threads 24
# tla-mc, compiled by default; TLAMC_MODE= runs the interpreter
scripts/tlamc_bench.sh 24 specs/ewd998-tlamc/EWD998.tla EWD998_N4_safety.cfg ewd998-n4-w24
# build the PTX and the GPU host on the CPU first, so no job holds the GPU while compiling
homebased task run --name "tla-gpu build" -- scripts/build-gpu.sh
# GPU jobs run at low priority with a 1 h timeout; GPU_TIMEOUT=30m or less gets medium, and a
# longer blocker or likely winner needs GPU_MEDIUM="reason" (the queue rule for the shared GPU),
# and GPU_LOW=1 keeps a quick follow-up at low
# GPU: check N=3 under memcheck, bench N=4, fingerprint capacity
scripts/gpu-submit.sh <tag> check,bench,fp
# LamportMutex: CPU arms in sequence (hand-compiled 24 and 1 threads, tla-mc), then GPU
scripts/lm_cpu_suite.sh
scripts/gpu-submit.sh <tag> lmcheck,lmbench,lmbig,lmncu
# generated models: regenerate model/gen, check one on the CPU, then the GPU phases
scripts/gen_models.sh
cargo run --release --manifest-path host/Cargo.toml -- gen-cpu-bfs --model lm_c6
scripts/gpu-submit.sh <tag> gencheck,genbench,genbig,genpc,genncu
# compact visited set against the 8-byte table: on the CPU, then the GPU phase
scripts/compact_check.py <host binary> ewd998_n3 lm_c6 pc_r2
scripts/gpu-submit.sh <tag> compact
# interim size test: the GPU arm (EWD998 N=4 at 1.57B and 2.13B states), then the CPU arm on
# the compact set under a 20 GiB scope once the box is idle, as a homebased task
scripts/gpu-submit.sh <tag> sizetest
homebased task run --name "size CPU arm" --timeout 24h -- scripts/size_cpu_arm.sh <tag> ewd998big_n4 145066694 268435456
# generated CPU arms on 24 threads, waiting for an idle box
scripts/gen_cpu_suite.sh
# tlaplus/Examples corpus: which models generate (results/gen/sweep.tsv), then check those
# against their manifest counts (results/gen/sweep-check.tsv; builds host with feature sweep
# from model/sweep/, which is not committed; both pass --skip-liveness, and rows checked for
# safety only are marked so; a model whose run stops on encoding overflow is regenerated
# with --int-bits 8 and rechecked once, and its row says so; the specs/regress fixtures run
# with them and are counted apart. SWEEP_CFGS picks cfgs, SWEEP_TIMEOUT lifts the 600 s
# limit and SWEEP_TSV writes elsewhere, as for the large KVS model:
# SWEEP_CFGS=specifications/KeyValueStore/MCKVSSafetyLarge.cfg SWEEP_TIMEOUT=14400
# SWEEP_TSV=results/gen/sweep-check-kvs-large.tsv scripts/sweep_check.py)
scripts/gen_sweep.py
scripts/cpu-submit.sh "corpus recheck" --timeout 6h -- "$PWD/scripts/sweep_check.py"
```

`gpu-run.sh` phases: `check`, `bench`, `size`, `n5`, `ncu` and `fp` for EWD998; `lmcheck`, `lmbench`, `lmbig` and `lmncu` for LamportMutex; `gencheck` (every generated model against TLC's counts, plus memcheck), `compact` (the compact set against the 8-byte table, plus memcheck), `pciediag` (copy cases and the link under load), `sizeprobe` (EWD998 N=4 bounds past 1.57B states), `sizetest` (the generated N=4 models at 1.57B and 2.13B states on the compact set, with per-level candidates), `kvs` (KeyValueStore Small against TLC, Medium against the CPU checker, Large on a 2^28-bucket compact set, twice), `sym` (the `specs/sym/` models against TLC on the plain table and the compact set, each also under memcheck, and `kvs_medium_nosym` against the CPU checker), `genbench` (hand-compiled against generated, in ABBA rounds), `genbig`, `genpc` (PaxosCommit a4 and RM3) and `genncu` for generated models. Each runs for both the mask kernel and the inline ablation. Outputs go to `results/gpu/<tag>/`. Each run first makes a dry pass of the same script on the CPU, in which the host only parses and validates each command line (`TLAGPU_ARGS_ONLY=1`) and `compute-sanitizer`, `ncu` and `nvidia-smi` check their flags without GPU work, so a refused command line fails the job before anything runs on the GPU; `GPU_RUN_DRY=1` runs only that pass, and `TLAGPU_BIN` points the script at another host binary. `CPU_CMD=lm-cpu-bfs scripts/cpu_bench.sh` runs the LamportMutex CPU arm.

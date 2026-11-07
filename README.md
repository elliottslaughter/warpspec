# TLA+ GPU model checker spike

EWD998 and LamportMutex are each hand-compiled into one Rust successor function. Each is explored by a cuda-oxide GPU BFS and by a CPU BFS that uses the same visited set, and the counts are checked against TLC and tla-mc. EWD998 packs into one exact u64; LamportMutex packs into eight words with a 64-bit fingerprint, as the value-heavy kill test. Findings and numbers are in `~/code/research/gpu-kernels/tla-gpu-model-checker/`.

This repo was split out of `private-workbench/experiments/tla-gpu-model-checker/` with its history. Job specs in `jobs/` from before the move still name the old path.

## Layout

| Path | What |
|---|---|
| `model/ewd998.rs` | The `no_std` model: state packing, Init, successors, invariants. Both crates include it with `#[path]` |
| `model/lamport.rs` | The `no_std` LamportMutex model: 64-byte state layout, enabled-action mask, successors, invariants, fingerprint. `successors_inline` is the ablation with emit code at every action |
| `kernels/` | cuda-oxide kernel crate, pinned to `praveenperera/cuda-rust` rev `4e267d0`, toolchain 1.99.1. `ptx/` holds the committed PTX and ptxas output |
| `host/` | CLI with `cpu-bfs`, `gpu-bfs` (behind feature `gpu`) and `fp-bench` for EWD998, and `lm-cpu-bfs` and `lm-gpu-bfs` (`--inline` for the ablation) for LamportMutex. It prints one JSON object per run |
| `specs/ewd998/` | EWD998 from tlaplus/Examples `ca16805` with safety-only configs, plus `MC_EWD998_big` with wider bounds |
| `specs/lamport_mutex/` | LamportMutex from tlaplus/Examples `ca16805`, with `MC_c<k>.cfg` (N = 3) and `MC_n4_c<k>.cfg` (N = 4) for maxClock = k and MaxNat = k + 1 |
| `specs/ewd998-tlamc/` | The same spec with `Sum` rewritten as a recursive fold, because tla-mc 0.2.2 rejects CommunityModules' `MapThenFoldSet` |
| `scripts/scan_features.py` | Feature-usage scan of `corpus/examples` and `corpus/industrial` |
| `scripts/JfrSplit.java` | Splits a TLC JFR recording into evaluation, fingerprinting, FPSet and queue time. Run it with `java scripts/JfrSplit.java <file>` |
| `results/` | Raw JSON and logs. JFR files are gitignored |
| `jobs/` | GPU queue job specs. Their logs are gitignored |

`corpus/`, `tools/` and `third_party/` are gitignored, so they have to be fetched again:

- `corpus/examples` is tlaplus/Examples at `ca16805`.
- `corpus/industrial` holds 38 shallow clones, listed in `corpus/industrial/MANIFEST.tsv`.
- `tools/` holds `tla2tools.jar` v1.8.0, CommunityModules-deps, and `tlapm-lib/TLAPS.tla`.
- `third_party/` holds tla-mc at `00c2ef6` and CommunityModules at `057f66c`.

## Running

CPU-only runs can go straight through homebased tasks; GPU work must go through the queue.

```bash
# TLC oracle: workers, spec, cfg, tag; writes results/tlc/<tag>.log
scripts/tlc_bench.sh 24 specs/ewd998/EWD998.tla EWD998_N4_safety.cfg ewd998-n4-w24
# same successor function on the CPU; writes results/cpu/<tag>.json
scripts/cpu_bench.sh ewd998-n4-t24 --n 4 --threads 24
# tla-mc, compiled by default; TLAMC_MODE= runs the interpreter
scripts/tlamc_bench.sh 24 specs/ewd998-tlamc/EWD998.tla EWD998_N4_safety.cfg ewd998-n4-w24
# build the PTX and the GPU host on the CPU first, so no job holds the GPU while compiling
homebased task run --name "tla-gpu build" -- scripts/build-gpu.sh
# GPU: check N=3 under memcheck, bench N=4, fingerprint capacity
scripts/gpu-submit.sh <tag> check,bench,fp
# LamportMutex: CPU arms in sequence (hand-compiled 24 and 1 threads, tla-mc), then GPU
scripts/lm_cpu_suite.sh
scripts/gpu-submit.sh <tag> lmcheck,lmbench,lmbig,lmncu
```

`gpu-run.sh` phases: `check`, `bench`, `size`, `n5`, `ncu` and `fp` for EWD998; `lmcheck`, `lmbench`, `lmbig` and `lmncu` for LamportMutex, each run for both the mask kernel and the inline ablation. Outputs go to `results/gpu/<tag>/`. `CPU_CMD=lm-cpu-bfs scripts/cpu_bench.sh` runs the LamportMutex CPU arm.

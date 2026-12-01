# Benchmarks and TLC parity

Wherever TLC 1.8.0 (dev rev `c058b21` for headline timings; release `40a7882` in newer corpus logs) has a result, the generated model is checked for the same distinct-state count, generated-state count (TLC's "states generated") and search depth. Raw JSON for every run is in `results/`, and TLC's logs are in `results/tlc/`.

## Speed

The machine has one NVIDIA RTX 5090 (32 GB) and an Intel Core Ultra 7 270K Plus (24 cores, 56 GB RAM). The generated CPU checker ran with 24 threads; CPU and GPU times are medians of 2 to 6 runs of search time, without allocation or module load. TLC (`c058b21`) ran with 24 workers and default `MSBDiskFPSet`, and its times are single runs of its reported total. (With `OffHeapDiskFPSet`, TLC runs EWD998 N = 4 in 330.1 s; see `results/tlc/ewd998-n4-w24-offheap.log`.) The RTX 5090 and CPU timings predate the invariant-name change in `0cab135`, which also touches the generated code; on the L40S, PaxosCommit RM = 3 took 4.70 s before it and 4.77 s after.

| Model | Distinct states | Generated | Depth | TLC | CPU | GPU |
|---|---:|---:|---:|---:|---:|---:|
| EWD998, N = 4 | 248,006,200 | 2,696,907,118 | 104 | 401.5 s | 5.93 s | 0.121 s |
| LamportMutex, N = 4, maxClock = 5 | 561,679,480 | 4,003,020,830 | 65 | 1,824 s | 16.55 s | 0.473 s |
| PaxosCommit, RM = 2, 4 acceptors | 21,180,165 | 299,056,063 | 34 | 101 s | 0.717 s | 0.018 s |
| PaxosCommit, RM = 3, 3 acceptors | 1,357,590,081 | 25,802,622,634 | 41 | 4 h 40 min | 74.9 s | 3.65 s |
| KeyValueStore `MCKVSSafetyLarge` (SYMMETRY) | 594,616,815 | 13,385,471,536 | 30 | not run (1) | not run (2) | 3.93 s |
| EWD998, N = 4, pending ≤ 5, compact visited set | 2,127,805,446 | 23,823,264,566 | 136 | not run (3) | not run (2) | 3.91 s |

1. tlaplus/Examples records a successful 7 h 16 min TLC run of `MCKVSSafetyLarge` but no state counts. The counts here come from repeated GPU runs that agree. The same spec matches TLC exactly on `MCKVSSafetySmall`, and on `MCKVSSafetyMedium`, which uses the same SYMMETRY over two transaction ids instead of three.
2. The model doesn't fit the CPU checker's default fingerprint table, and a compact-set CPU run needs more RAM than the machine had free.
3. Checked against a hand-written GPU model of the same spec, not against TLC. The same configuration with tighter bounds (1,566,720,292 states) matches TLC exactly.

On these models the GPU runs the same generated code 20 to 49 times faster than the 24-core CPU build. The last row uses the compact visited set at 0.9 load, 5.93 bytes a state.

The generator was written without looking at PaxosCommit. On RM = 3, GPU search took 3.65 s against 74.9 s for the 24-core generated CPU search (20.5×) and 4 h 40 min for TLC total.

## tlaplus/Examples coverage

`scripts/gen_sweep.py` runs the generator on all 191 exhaustive models listed in the tlaplus/Examples manifests (commit `ca16805`), with liveness skipped. `scripts/sweep_check.py` then runs each generated model on the CPU and compares it with TLC. The results are in `results/gen/sweep.tsv` and `results/gen/sweep-check.tsv`.

| Outcome | Models |
|---|---:|
| Same distinct, generated and depth as TLC | 107 |
| Stops on the invariant TLC reports violated | 9 |
| Not compared (below) | 3 |
| **Generated** | **119** |
| Refused at generation | 72 |

59 of the 107 exact matches have liveness properties, so they match for safety only.

The 9 violations, with the invariant both report: DieHard and MCDieHarder (`NotSolved`), MissionariesAndCannibals (`Solution`), StaleShrinkV3Cascade and StaleShrinkV6TooShort (`Safety`), ACP_NB_WRONG_TLC (`AC1`), MC_spanning (`TypeOK`), and both Tower of Hanoi configs (`NotSolved`). EWD998 runs at `--int-bits 8`.

The 3 not compared:

- `MCKVSSafetyLarge` does not fit the CPU sweep: its 594,616,815 states outgrow the sweep's hash table, and the last sweep's run was killed for memory (an earlier capacity-limited CPU check in `results/gen/sweep-check-kvs-large.tsv` hit `table full`). Its GPU counts are in the table above.
- SpecificationRefinement's `bad` config fails its `Refinement` PROPERTY, an action property the manifest records as a liveness failure. This checker skips such properties with `--skip-liveness`, so it reports success on the invariants alone and is not compared.
- `c1cs` has no TLC result to compare with.

No generated model gives a count or verdict that differs from TLC's. The generator's own regression fixtures (`specs/regress/`: 10 with TLC counts, 2 where TLC fails evaluating an invariant, and 1, `SymBounds`, that must be refused) also pass.

### What the refused models need

| Cause | Models |
|---|---:|
| A variable with no TypeOK type whose Init gives no usable shape (empty functions or sequences, `Nat`, `Seq(S)`, strings) | 21 |
| A config with neither SPECIFICATION nor INIT/NEXT | 10 |
| Modules the generator doesn't load (TLCExt, Randomization, braf's Common) | 7 |
| Parser gaps: `\cdot`, parameterized INSTANCE, Bitwise `\|`, a definition form in diskpaxos's `Synod.tla` | 7 |
| VIEW | 5 |
| Infinite sets in invariants or actions (`Seq(S)`, `Nat`, `Int`) | 5 |
| Bitsets over more than 4,096 elements | 3 |
| Generation over 120 s | 1 |
| Other single constructs | 13 |

### TLC references

A model's reference counts come from, in order: a single-worker TLC v1.8.0 log in `results/tlc/examples/`, a log in `results/tlc/` named in `scripts/sweep_check.py`'s `local_oracle`, then the tlaplus/Examples manifest. Every model compared above has a TLC log or manifest counts; EWD998's log comes from `specs/ewd998/EWD998_N4_safety.cfg`, the same cfg without its liveness PROPERTIES. With one worker, TLC's reported depth is the BFS depth. Several manifests record a deeper depth from multi-worker runs: EWD840 10 against 9, ElevatorSafetySmall 37 against 36, and btree's `kvstore.cfg` 11 against 9. In each case the single-worker log agrees with the generated model. `scripts/tlc_examples_oracle.py` writes those logs.

## GPU verification

The CPU results above were also checked on a GPU of a different generation: an NVIDIA L40S (48 GB, Ada, sm_89) on Modal (about 7 minutes total), running PTX built for sm_89. Results are in `results/gpu/modal-l40s/`.

- 97 tlaplus/Examples configurations and 6 regression fixtures (`specs/regress/`) reproduced the CPU results: 89 against TLC reference counts and 8 by the invariant TLC names. The 12 configurations and 1 fixture with more than 1 MB of generated Rust were left out of the bundle (`MCBakery`, `bosco`, `PConProof`, `VoteProof`, `CoffeeCan1000Beans`, `ElevatorSafetyLarge`, `ElevatorSafetyMedium`, `MCPaxosSmall`, `SpanTree`, `AllocatorImplementation`, `Hanoi.toolbox/Model_1/MC.cfg`, `PaxosCommit` and `SetJoin`).
- All 21 configurations of the benchmark suite in `scripts/gpu-run.sh` matched TLC reference counts with both the mask-loop and `--inline` successor code, and `compute-sanitizer` memcheck was clean on all 20 runs it covers.
- `MCKVSSafetyLarge` gave 594,616,815 / 13,385,471,536 / 30, the same as on the RTX 5090.
- PaxosCommit RM = 3 took 4.77 s, against 3.65 s on the RTX 5090.

## Reproducing

Benchmark models on the CPU, and their regeneration:

```bash
scripts/gen_models.sh && git diff --exit-code model/gen
cargo run --release --manifest-path host/Cargo.toml -- gen-cpu-bfs --model pc_r3 --slots 1800000000 --threads 24
```

The tlaplus/Examples sweep, which needs `corpus/examples` and, for new TLC references, `tla2tools.jar` and CommunityModules (the generator has its own copy of CommunityModules):

```bash
cargo build --release --manifest-path gen/Cargo.toml
python3 scripts/gen_sweep.py                # results/gen/sweep.tsv
python3 scripts/tlc_examples_oracle.py      # optional: single-worker TLC logs
python3 scripts/sweep_check.py              # results/gen/sweep-check.tsv
```

GPU timing and regression runs: after `scripts/build-gpu.sh` (or with `TLAGPU_BIN` set), run `scripts/gpu-run.sh <tag> <phases>`, where `gencheck`, `genbench`, `genpc`, `kvs` and `sym` are the phases for generated models. Results land in `results/gpu/<tag>/`.

GPU verification of the corpus. Build the bundle on a CPU machine with cuda-oxide installed, then run it on the GPU machine:

```bash
GPU_VERIFY_ARCH=sm_89 python3 scripts/gpu_verify.py build   # ~/.cache/tla-gpu/gpu-verify.tgz
# on the GPU machine
tar xzf gpu-verify.tgz && python3 gpu-verify/gpu_verify.py run
# or on Modal, one L40S, with a 20-minute cap
modal run scripts/gpu_verify_modal.py
```

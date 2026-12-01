# Benchmarks and TLC parity

Wherever TLC 1.8.0 (dev rev `c058b21` for headline timings; release `40a7882` in newer corpus logs) has a result, the generated model is checked for the same distinct-state count, generated-state count (TLC's "states generated") and search depth. Raw JSON for every run is in `results/`, and TLC's logs are in `results/tlc/`.

## Speed

The machine has one NVIDIA RTX 5090 (32 GB) and an Intel Core Ultra 7 270K Plus (24 cores, 56 GB RAM). The generated CPU checker ran with 24 threads; CPU and GPU times are medians of 2 to 6 runs of search time, without allocation or module load. TLC (`c058b21`) ran with 24 workers and default `MSBDiskFPSet`, and its times are single runs of its reported total. (With `OffHeapDiskFPSet`, TLC runs EWD998 N = 4 in 330.1 s; see `results/tlc/ewd998-n4-w24-offheap.log`.)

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
| Same distinct, generated and depth as TLC | 87 |
| Invariant violation where TLC reports one (matched by violation category) | 9 |
| Success, where the manifest records success but no counts | 11 |
| Not compared (below) | 4 |
| **Generated** | **111** |
| Refused at generation | 80 |

46 of the 87 exact matches have liveness properties, so they match for safety only.

The 9 violations are DieHard, MCDieHarder, MissionariesAndCannibals, StaleShrinkV3Cascade, StaleShrinkV6TooShort, ACP_NB_WRONG_TLC, MC_spanning and both Tower of Hanoi configs (`Hanoi.toolbox/Model_1/MC.cfg` and `Hanoi_anim.cfg`). The 11 count-less successes are MCKVSSafetyMedium, three Elevator configs, MCPaxosSmall, two Slush configs, aba_asyn_byz, bcastFolklore, PConProof and EWD998 at `--int-bits 8` (`MCKVSSafetyMedium` and `EWD998` also match exact TLC logs in `results/tlc/`, though the automated sweep consulted only the manifest for them).

The 4 not compared:

- `MCKVSSafetyLarge` ran past the CPU sweep's 600 s limit (an earlier capacity-limited CPU check in `results/gen/sweep-check-kvs-large.tsv` hit `table full`). Its GPU counts are in the table above.
- SimplifiedFastPaxos `FastPaxos.cfg` generates 13.6 MB of Rust, which did not compile within 40 minutes.
- SpecificationRefinement's `bad` config fails a liveness property under TLC, which this checker doesn't test. Its safety part agrees.
- `c1cs` has no TLC result to compare with.

No generated model gives a count or verdict that differs from TLC's. The generator's own regression fixtures (`specs/regress/`: 5 with TLC counts and 1, `SymBounds`, that must be refused) also pass.

### What the refused models need

| Cause | Models |
|---|---:|
| A variable with no TypeOK type whose Init gives no usable shape (empty functions or sequences, `Nat`, `Seq(S)`, strings) | 21 |
| A config with neither SPECIFICATION nor INIT/NEXT | 10 |
| Modules the generator doesn't load (TLCExt, Randomization, braf's Common) | 7 |
| Parser gaps: `\cdot`, parameterized INSTANCE, Bitwise `\|`, a definition form in diskpaxos's `Synod.tla` | 7 |
| VIEW | 5 |
| Infinite sets in invariants or actions (`Seq(S)`, `Nat`, `Int`) | 5 |
| Runtime set operations that unroll past the code-size or staging cap | 4 |
| Bitsets over more than 4,096 elements | 3 |
| Generation over 120 s | 3 |
| Other single constructs | 15 |

### TLC references

A model's reference counts come from, in order: a single-worker TLC v1.8.0 log in `results/tlc/examples/`, a log named in the manifest's `local_oracle`, then the tlaplus/Examples manifest. With one worker, TLC's reported depth is the BFS depth. Several manifests record a deeper depth from multi-worker runs: EWD840 10 against 9, ElevatorSafetySmall 37 against 36, and btree's `kvstore.cfg` 11 against 9. In each case the single-worker log agrees with the generated model. `scripts/tlc_examples_oracle.py` writes those logs.

## GPU verification

The CPU results above were also checked on a GPU of a different generation: an NVIDIA L40S (48 GB, Ada, sm_89) on Modal (about 7 minutes total), running PTX built for sm_89. Results are in `results/gpu/modal-l40s/`.

- 96 tlaplus/Examples configurations and the 5 regression fixtures (`specs/regress/`) reproduced the CPU results: 81 against TLC reference counts, 8 by violation category, and 7 against CPU reference counts where TLC recorded none. The 11 configurations with more than 1 MB of generated Rust were left out of the bundle (`MCBakery`, `bosco`, `PConProof`, `VoteProof`, `CoffeeCan1000Beans`, `ElevatorSafetyLarge`, `ElevatorSafetyMedium`, `MCPaxosSmall`, `SpanTree`, `Hanoi.toolbox/Model_1/MC.cfg` and `PaxosCommit`).
- In the 21-configuration benchmark suite in `scripts/gpu-run.sh`, 20 matched TLC reference counts and 1 (`kvs_medium_nosym`) matched CPU reference counts, with both the mask-loop and `--inline` successor code, and `compute-sanitizer` memcheck was clean on all 20 runs it covers.
- `MCKVSSafetyLarge` gave 594,616,815 / 13,385,471,536 / 30, the same as on the RTX 5090.
- PaxosCommit RM = 3 took 4.70 s, against 3.65 s on the RTX 5090.

## Reproducing

Benchmark models on the CPU, and their regeneration:

```bash
scripts/gen_models.sh && git diff --exit-code model/gen
cargo run --release --manifest-path host/Cargo.toml -- gen-cpu-bfs --model pc_r3 --slots 1800000000 --threads 24
```

The tlaplus/Examples sweep, which needs `corpus/examples`, CommunityModules and, for new TLC references, `tla2tools.jar`:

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

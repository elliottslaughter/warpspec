# warpspec

An explicit-state model checker for TLA+ that compiles a spec and its TLC config to Rust, then runs breadth-first search on an NVIDIA GPU or on every core of a CPU. Its counts are compared against TLC 1.8.0 (dev rev `c058b21` and release `40a7882`): the same distinct states, generated states and search depth. This is research code.

## Benchmarks

One RTX 5090 against TLC (`c058b21`, 24 workers, default `MSBDiskFPSet`) and the same generated code on 24 CPU threads. CPU and GPU times are search time; TLC's are its reported total.

| Model | Distinct states | TLC | CPU | GPU |
|---|---:|---:|---:|---:|
| EWD998, N = 4 | 248,006,200 | 401.5 s | 5.93 s | 0.121 s |
| LamportMutex, N = 4, maxClock = 5 | 561,679,480 | 1,824 s | 16.55 s | 0.473 s |
| PaxosCommit, RM = 3 | 1,357,590,081 | 4 h 40 min | 74.9 s | 3.65 s |
| KeyValueStore `MCKVSSafetyLarge` | 594,616,815 | — | — | 3.93 s |
| EWD998, N = 4, pending ≤ 5 | 2,127,805,446 | — | — | 3.91 s |

Every count TLC reported matches exactly (with `OffHeapDiskFPSet`, TLC runs EWD998 N = 4 in 330.1 s). [docs/benchmarks.md](docs/benchmarks.md) has generated-state counts, depths, how each number was measured and where the counts for the two rows TLC didn't run come from.

## tlaplus/Examples

The generator produces Rust for 152 of the 191 exhaustive-search configurations in [tlaplus/Examples](https://github.com/tlaplus/Examples) (145 with liveness checking enabled and 7 with `--skip-liveness`). On the CPU, 148 agree with TLC 1.8.0: 134 match TLC's distinct, generated and depth counts, 13 stop on the same violated invariant TLC names, and 1 stops on the same violated action property (`SpecificationRefinement/bad`). One fails closed at run time with an encoding overflow (`EWD998Chan`, whose channels mix two record shapes), 3 could not be compared on the CPU (2 have no TLC oracle and `MCKVSSafetyLarge` times out on 4 CPU threads, running in 3.93 s on the GPU), and none gives a wrong count or verdict. All 72 regression fixtures (safety, liveness, bundled modules and traces) and all 16 counterexample traces match TLC. On an NVIDIA L40S (verified before the host-only trace/liveness/xtask additions, with unchanged PTX), all 104 configurations under 250 KB of generated Rust reproduced the CPU results (95 against TLC counts, 9 by invariant name), all 35 regression fixtures under 250 KB matched TLC, and all 21 cases of the benchmark suite matched TLC counts; see [docs/benchmarks.md](docs/benchmarks.md#gpu-verification).

## Quickstart

Install `warpspec` and the generator `tla-gpu-gen` (Linux x86_64 and aarch64, macOS on Apple silicon). Each check compiles the spec to native code with `cargo`, so a Rust toolchain (1.88 or newer) and a C compiler are needed too. `install.sh` puts both binaries in `~/.local/bin` (`--to DIR` to change it, `--skill-dir ~/.claude/skills` to add the agent skill). npm ships the same binaries, so `npx warpspec check Spec.tla` runs a check without installing anything:

```bash
curl -LSfs https://github.com/praveenperera/warpspec/releases/latest/download/install.sh | sh
# or with npm (Node 18 or newer):  npm install -g warpspec
# or with cargo-binstall, one crate at a time:
#   cargo binstall --git https://github.com/praveenperera/warpspec warpspec
#   cargo binstall --git https://github.com/praveenperera/warpspec tla-gpu-gen
# or from a checkout:      cargo install --path cli && cargo install --path gen  # Rust 1.89 or newer
```

Then check a spec. The cfg defaults to the `.cfg` beside the spec, and `CommunityModules`, `TLCExt` and `Randomization` are built into the generator:

```bash
warpspec check specs/lamport_mutex/MCLamportMutex.tla
warpspec check specs/ewd998/EWD998.tla specs/ewd998/EWD998_N3_safety.cfg
```

```
Model checking completed. No error has been found.
2729079 states generated, 724274 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 61.
```

TLC gives the same numbers:

| Spec | Distinct | Generated | Depth |
|---|---:|---:|---:|
| MCLamportMutex | 724,274 | 2,729,079 | 61 |
| EWD998, N = 3 | 1,520,618 | 11,238,019 | 59 |

`warpspec check` runs the generator, compiles the generated model against the CPU and GPU drivers in `host/`, and caches the compiled runner under `~/.cache/warpspec`. The first check also builds the drivers' dependencies (6 s on a 24-core machine). After that, a new spec compiles in a second or two, and an unchanged one starts at once. Its exit codes are TLC 1.8.0's: 0 for no error, 12 for a violated invariant or safety/action property, 13 for a violated liveness property, 11 for deadlock, 10 for a false assumption, 76 for an error evaluating an invariant and 75 for one computing a successor. It exits 1 when the check couldn't run (usage, an unsupported construct, a build failure or a full table). TLC instead exits 14 for a failed `Assert` in an action; warpspec can't tell that from other action errors and exits 75. `--json` prints one JSON object for scripts and coding agents, and [skills/warpspec/SKILL.md](skills/warpspec/SKILL.md) is an agent skill for using it.

| Flag | |
|---|---|
| `--cpu`, `--gpu` | Pick the driver. By default the GPU is used when an NVIDIA GPU and the cuda-oxide toolchain are present, and the CPU otherwise |
| `--threads N\|auto` | CPU threads (default: one per core) |
| `--slots N`, `--compact BUCKETS` | Size the fingerprint table (8 bytes a slot, 2^27 by default), or use the compact table (about 6 bytes a state); both take `2^k` |
| `--lib DIR`, `--int-bits N`, `--skip-liveness` | Passed to the generator |
| `--no-trace`, `--trace-limit N` | Skip counterexample trace reconstruction, or cap the states shown on an invariant or deadlock failure |
| `--json` | One JSON object on stdout |
| `--cache-dir DIR`, `--no-cache`, `--build-only` | Cache location (or `WARPSPEC_CACHE_DIR`), a scratch build that is thrown away, and a build that caches the runner without running it |

`warpspec gen Spec.tla Spec.cfg Out.rs` only writes the generated Rust.

A GPU check needs an RTX 50-series or other NVIDIA GPU, a driver for CUDA 12.8 or newer, and cuda-oxide (`cargo xtask build install-oxide`). It compiles the spec's kernels to PTX on the first run, which takes minutes for a large model. Without these, `--gpu` stops with a one-line setup hint. To build ahead on a machine without the GPU, run `WARPSPEC_ARCH=sm_120 warpspec check --gpu --build-only Spec.tla`. The committed regression models also run straight from `host/`:

```bash
cargo run --release --manifest-path host/Cargo.toml -- gen-cpu-bfs --model ewd998_n3 --threads 8
cargo run --release --manifest-path host/Cargo.toml --features gpu -- gen-gpu-bfs --model ewd998_n3
```

[docs/architecture.md](docs/architecture.md) covers the generator, the drivers, building the PTX and the repository layout.

## Limitations

- Liveness properties, fairness (WF and SF) and action properties are checked on the CPU only (`gen-cpu-bfs`), with the whole state graph in RAM. A violation reports the property and the lasso's stem and cycle lengths, not its states. The GPU driver checks safety only, with `--skip-liveness`. Temporal formulas outside the supported fragment ([docs/architecture.md](docs/architecture.md#liveness)), liveness under SYMMETRY, and VIEW are refused.
- There is no SANY front end. Each variable needs a type from a TypeOK-style `x \in S` invariant or from its Init values.
- The visited set and frontier must fit in GPU memory, or in RAM on the CPU.
- A violation names the invariant (`invariant violated: TypeOK`) or reports `deadlock`, and prints a shortest counterexample trace (see [Counterexample traces](docs/architecture.md#counterexample-traces)). When states at the same depth fail different invariants, the one earliest in the cfg is named, which can differ from the one TLC reaches first.
- Anything the generator can't lower stops generation with an error, and a full table or an out-of-range value stops the run.

## License

Copyright 2026 Praveen Perera. Licensed under the [Apache License, Version 2.0](LICENSE). Specs copied from tlaplus/Examples, the TLA+ modules built into the generator (`gen/modules/`) and the cuda-rust code in the committed PTX keep their own licenses; see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

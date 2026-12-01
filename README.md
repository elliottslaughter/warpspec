# tla-gpu-model-checker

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

With liveness skipped, the generator produces Rust for 147 of the 191 exhaustive-search configurations in [tlaplus/Examples](https://github.com/tlaplus/Examples). On the CPU, 130 match TLC's distinct, generated and depth counts, and 12 stop on the same violated invariant TLC names. One fails closed at run time with an encoding overflow (`EWD998Chan`, whose channels mix two record shapes), 4 could not be compared, and none gives a wrong count or verdict. On an NVIDIA L40S, all 104 configurations under 250 KB of generated Rust reproduced the CPU results (95 against TLC counts, 9 by invariant name), all 35 regression fixtures under 250 KB matched TLC, and all 21 cases of the benchmark suite matched TLC counts; see [docs/benchmarks.md](docs/benchmarks.md#gpu-verification).

## Quickstart

Needs Rust 1.88 or newer. Each run uses about 1 GiB of RAM.

```bash
git clone https://github.com/praveenperera/tla-gpu-model-checker && cd tla-gpu-model-checker
cargo run --release --manifest-path host/Cargo.toml -- gen-cpu-bfs --model ewd998_n3 --threads 8
cargo run --release --manifest-path host/Cargo.toml -- gen-cpu-bfs --model pc_r2 --threads 8
```

Each run prints one JSON line. TLC gives the same numbers:

| Model | `distinct` | `generated_all` | `depth` |
|---|---:|---:|---:|
| `ewd998_n3` | 1,520,618 | 11,238,019 | 59 |
| `pc_r2` | 1,321,761 | 16,959,159 | 28 |

On an RTX 50-series GPU, with a driver for CUDA 12.8 or newer (other GPUs need the PTX rebuilt; see [Building for the GPU](docs/architecture.md#building-for-the-gpu)):

```bash
cargo run --release --manifest-path host/Cargo.toml --features gpu -- gen-gpu-bfs --model ewd998_n3
```

[docs/architecture.md](docs/architecture.md) shows how to check your own spec and covers the generator, building the PTX and the repository layout.

## Limitations

- Liveness properties, fairness (WF and SF) and action properties are checked on the CPU only (`gen-cpu-bfs`), with the whole state graph in RAM. A violation reports the property and the lasso's stem and cycle lengths, not its states. The GPU driver checks safety only, with `--skip-liveness`. Temporal formulas outside the supported fragment ([docs/architecture.md](docs/architecture.md#liveness)), liveness under SYMMETRY, and VIEW are refused.
- There is no SANY front end. Each variable needs a type from a TypeOK-style `x \in S` invariant or from its Init values.
- The visited set and frontier must fit in GPU memory, or in RAM on the CPU.
- A violation names the invariant (`invariant violated: TypeOK`) or reports `deadlock`, and prints a shortest counterexample trace (see [Counterexample traces](docs/architecture.md#counterexample-traces)). When states at the same depth fail different invariants, the one earliest in the cfg is named, which can differ from the one TLC reaches first.
- Anything the generator can't lower stops generation with an error, and a full table or an out-of-range value stops the run.

## License

Copyright 2026 Praveen Perera. Licensed under the [Apache License, Version 2.0](LICENSE). Specs copied from tlaplus/Examples, the TLA+ modules built into the generator (`gen/modules/`) and the cuda-rust code in the committed PTX keep their own licenses; see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

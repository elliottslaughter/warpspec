# tla-gpu-model-checker

An explicit-state model checker for TLA+ that compiles a spec and its TLC config to Rust, then runs breadth-first search on an NVIDIA GPU or on every core of a CPU. Its counts are compared against TLC v1.8.0: the same distinct states, generated states and search depth. This is research code.

## Benchmarks

One RTX 5090 against TLC v1.8.0 with 24 workers and the same generated code on 24 CPU threads. CPU and GPU times are search time; TLC's are its reported total.

| Model | Distinct states | TLC | CPU | GPU |
|---|---:|---:|---:|---:|
| EWD998, N = 4 | 248,006,200 | 401.5 s | 5.93 s | 0.121 s |
| LamportMutex, N = 4, maxClock = 5 | 561,679,480 | 1,824 s | 16.55 s | 0.473 s |
| PaxosCommit, RM = 3 | 1,357,590,081 | 4 h 40 min | 74.9 s | 3.65 s |
| KeyValueStore `MCKVSSafetyLarge` | 594,616,815 | — | — | 3.93 s |
| EWD998, N = 4, pending ≤ 5 | 2,127,805,446 | — | — | 3.91 s |

Every count TLC reported matches exactly. [docs/benchmarks.md](docs/benchmarks.md) has generated-state counts, depths, how each number was measured and where the counts for the two rows TLC didn't run come from.

## tlaplus/Examples

The generator compiles 111 of the 191 exhaustive models in [tlaplus/Examples](https://github.com/tlaplus/Examples). Of those, 107 agree with TLC on the CPU: 87 with the same counts, 9 with the same violation and 11 that succeed where TLC recorded no counts. The other 4 could not be compared. No model gives a different count or verdict. On an NVIDIA L40S, the 96 of those with under 1 MB of generated Rust gave the same results on the GPU, as did the 21 benchmark and regression models; see [docs/benchmarks.md](docs/benchmarks.md#gpu-verification).

## Quickstart

Needs Rust 1.85 or newer (edition 2024). Each run uses about 1 GiB of RAM.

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

- Safety only: invariants and `[]P` properties are checked. Liveness and fairness are refused unless `--skip-liveness` is given, and VIEW is refused.
- There is no SANY front end. Each variable needs a type from a TypeOK-style `x \in S` invariant or from its Init values.
- The visited set and frontier must fit in GPU memory, or in RAM on the CPU.
- A violation names the failing invariant but gives no counterexample trace.
- Anything the generator can't compile stops generation with an error, and a full table or an out-of-range value stops the run.

## License

Copyright 2026 Praveen Perera. Licensed under the [Apache License, Version 2.0](LICENSE). Specs copied from tlaplus/Examples, the vendored `Bags.tla` and the cuda-rust code in the committed PTX keep their own licenses; see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/logo-light.svg">
    <img alt="warpspec" src="assets/logo-light.svg" width="377">
  </picture>
</p>

# warpspec

An explicit-state model checker for TLA+ that compiles a spec and its TLC config to Rust, then runs breadth-first search on an NVIDIA GPU or across every CPU core. It matches TLC 1.8.0 on distinct states, generated states, and search depth. Early alpha (`v0.1.0`) — the CLI, generated code, and supported TLA+ subset are still changing.

## Install

Prebuilt binaries for `warpspec` and `tla-gpu-gen` ship for Linux (`x86_64`, `aarch64`) and macOS (Apple silicon). Checking a spec compiles generated Rust with `cargo`, so you also need a Rust toolchain (1.88+, or 1.89+ to build from source) and a C compiler.

```bash
curl -LSfs https://github.com/praveenperera/warpspec/releases/latest/download/install.sh | sh
```

Or run with `npx` / install with npm (Node 18+), `cargo-binstall`, or from a checkout:

```bash
# npx (no install)
npx warpspec check Spec.tla

# npm
npm install -g warpspec

# cargo-binstall
cargo binstall --git https://github.com/praveenperera/warpspec warpspec
cargo binstall --git https://github.com/praveenperera/warpspec tla-gpu-gen

# from source
cargo install --path cli && cargo install --path gen
```

`install.sh` puts both binaries in `~/.local/bin` (`--to DIR` to change it, `--skill-dir ~/.claude/skills` to install the agent skill).

## Quickstart

Run `warpspec check` on a TLA+ spec. The config defaults to the `.cfg` beside the spec, and `CommunityModules`, `TLCExt`, and `Randomization` are built into the generator:

```bash
warpspec check specs/lamport_mutex/MCLamportMutex.tla
warpspec check specs/ewd998/EWD998.tla specs/ewd998/EWD998_N3_safety.cfg
```

```
Model checking completed. No error has been found.
2729079 states generated, 724274 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 61.
```

`warpspec check` compiles the spec into a cached native runner under `~/.cache/warpspec`. The first run builds shared driver dependencies; after that, a new spec compiles in a couple of seconds and an unchanged one starts immediately. Safety and deadlock violations print a shortest counterexample trace; liveness violations report the violated property and the lasso's stem and cycle lengths. Exit codes follow TLC 1.8.0 (`0` clean, `10` assumption failure, `11` deadlock, `12` safety violation, `13` liveness violation, `75` action evaluation error, `76` invariant evaluation error, `1` tool or build error). Pass `--json` for machine-readable output, or use [skills/warpspec/SKILL.md](skills/warpspec/SKILL.md) with a coding agent.

| Flag | |
|---|---|
| `--cpu`, `--gpu` | Pick the driver (defaults to GPU when an NVIDIA GPU and `cuda-oxide` are installed, CPU otherwise) |
| `--threads N\|auto` | CPU threads (default: one per core) |
| `--slots N`, `--compact BUCKETS` | Fingerprint table size (8 bytes/slot, `2^27` default) or compact table (~6 bytes/state); both take `2^k` |
| `--lib DIR`, `--int-bits N`, `--skip-liveness` | Generator options |
| `--no-trace`, `--trace-limit N` | Skip counterexample trace reconstruction, or cap the states a trace search keeps |
| `--json` | Emit one JSON object on stdout |
| `--cache-dir DIR`, `--no-cache`, `--build-only` | Override cache directory (`WARPSPEC_CACHE_DIR`), skip caching, or build without running |

`warpspec gen Spec.tla Spec.cfg Out.rs` writes only the generated Rust.

A GPU check needs an NVIDIA GPU, a CUDA 12.8+ driver, and `cuda-oxide` (`cargo xtask build install-oxide`). The first GPU run compiles the spec's kernels to PTX, which can take a few minutes for large models. To prebuild PTX on a machine without a GPU, run `WARPSPEC_ARCH=sm_120 warpspec check --gpu --build-only Spec.tla`.

## Benchmarks

One RTX 5090 against TLC 1.8.0 (24 workers), [tla-mc](https://github.com/ddalton/tla-mc) 0.2.2 (compiled, 24 workers), and the same generated code on 24 CPU threads. tla-mc, CPU, and GPU numbers are search time; TLC's are total wall time.

| Model | Distinct states | TLC | tla-mc | CPU | GPU |
|---|---:|---:|---:|---:|---:|
| EWD998, N = 4 | 248,006,200 | 401.5 s | 76.7 s | 5.93 s | 0.121 s |
| LamportMutex, N = 4, maxClock = 5 | 561,679,480 | 1,824 s | 402.9 s | 16.55 s | 0.473 s |
| PaxosCommit, RM = 3 | 1,357,590,081 | 4 h 40 min | 1 h 31 min | 74.9 s | 3.65 s |
| KeyValueStore `MCKVSSafetyLarge` | 594,616,815 | 7 h 16 min | > 10 min | — | 3.93 s |
| EWD998, N = 4, pending ≤ 5 | 2,127,805,446 | — | — | — | 3.91 s |

`warpspec` matches TLC on distinct states, generated states, and search depth wherever TLC recorded counts; tla-mc matches on distinct states and depth, and on generated states only for LamportMutex. [IronTLA](https://github.com/miolini/irontla) (`141bc2e`) runs none of these models: it can't parse EWD998 and runs out of memory with 24 workers on the rest. The KeyValueStore TLC time is the run recorded in tlaplus/Examples, and tla-mc's is from its own validation, where it did not finish in 10 minutes. See [docs/benchmarks.md](docs/benchmarks.md) for full counts, methodology, and GPU verification.

## tlaplus/Examples

`warpspec` compiles 152 of the 191 exhaustive-search models in [tlaplus/Examples](https://github.com/tlaplus/Examples). On the CPU, 148 agree with TLC 1.8.0 (134 on exact state counts and depth, 14 on the same violated invariant or action property), 1 fails closed at run time with an encoding overflow (`EWD998Chan`), and 3 have no CPU reference (`MCKVSSafetyLarge` runs on GPU in 3.93 s; 2 have no TLC oracle). None gives a wrong count or verdict. All 16 counterexample traces match TLC, and 104 models plus the benchmark suite are cross-checked on an NVIDIA L40S. On the same 191, tla-mc 0.4.0 (interpreted, one worker, 120 s per model) matches TLC's distinct states or violated property on 119, 100 of them also on generated states and depth, and IronTLA (one worker, 60 s per model) on 56, 53 of them also on generated states and depth. Per-model results are in `results/compare/`. See [docs/benchmarks.md](docs/benchmarks.md) for the full breakdown.

## Limitations

- Liveness properties, fairness (`WF`/`SF`), and action properties run on the CPU only and hold the state graph in RAM. A liveness violation reports the property and the lasso's stem and cycle lengths, not its states. GPU runs check safety only (`--skip-liveness`). Liveness under `SYMMETRY`, `VIEW`, and temporal formulas outside the supported fragment ([docs/architecture.md](docs/architecture.md#liveness)) are refused.
- There is no SANY front end yet. Each variable needs a type from a `TypeOK`-style `x \in S` invariant or from its `Init` values.
- The visited set and frontier must fit in GPU memory, or in RAM on the CPU.
- Unsupported constructs fail at generation time; full tables and out-of-range values stop the run.

[docs/architecture.md](docs/architecture.md) covers the generator, drivers, PTX builds, and repository layout.

## License

Copyright 2026 Praveen Perera. Licensed under the [Apache License, Version 2.0](LICENSE). Bundled TLA+ modules (`gen/modules/`), copied `tlaplus/Examples` specs, and the `cuda-rust` code in the committed PTX keep their own licenses; see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

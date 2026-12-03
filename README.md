# warpspec

An explicit-state model checker for TLA+ that compiles a spec and its TLC config to Rust, then runs breadth-first search on an NVIDIA GPU or across every CPU core. It matches TLC 1.8.0 on distinct states, generated states, and search depth. Early alpha — the CLI, generated code, and supported TLA+ subset are still changing.

## Benchmarks

One RTX 5090 against TLC 1.8.0 (24 workers), [tla-mc](https://github.com/ddalton/tla-mc) 0.2.2 (compiled, 24 workers), and the same generated code on 24 CPU threads. tla-mc, CPU, and GPU numbers are search time; TLC's are total wall time.

| Model | Distinct states | TLC | tla-mc | CPU | GPU |
|---|---:|---:|---:|---:|---:|
| EWD998, N = 4 | 248,006,200 | 401.5 s | 76.7 s | 5.93 s | 0.121 s |
| LamportMutex, N = 4, maxClock = 5 | 561,679,480 | 1,824 s | 402.9 s | 16.55 s | 0.473 s |
| PaxosCommit, RM = 3 | 1,357,590,081 | 4 h 40 min | 1 h 31 min | 74.9 s | 3.65 s |
| KeyValueStore `MCKVSSafetyLarge` | 594,616,815 | — | — | — | 3.93 s |
| EWD998, N = 4, pending ≤ 5 | 2,127,805,446 | — | — | — | 3.91 s |

`warpspec` matches every TLC row on distinct states, generated states, and search depth; tla-mc matches on distinct states and depth, and on generated states only for LamportMutex. [IronTLA](https://github.com/miolini/irontla) (`141bc2e`) runs none of these models: it can't parse EWD998 and runs out of memory with 24 workers on the rest. See [docs/benchmarks.md](docs/benchmarks.md) for full counts, methodology, and GPU verification.

## tlaplus/Examples

`warpspec` compiles 152 of the 191 exhaustive-search models in [tlaplus/Examples](https://github.com/tlaplus/Examples). On the CPU, 149 agree with TLC 1.8.0 (135 on exact state counts and depth, 14 on the same violated invariant or action property), and 3 have no CPU reference (`MCKVSSafetyLarge` runs on GPU in 3.93 s; 2 have no TLC oracle). None gives a wrong count or verdict. All 17 counterexample traces match TLC, and 104 models plus the benchmark suite are cross-checked on an NVIDIA L40S. On the same 191, tla-mc 0.4.0 (interpreted, one worker, 120 s per model) matches TLC's distinct states or violated property on 119, 100 of them also on generated states and depth, and IronTLA (one worker, 60 s per model) on 56, 53 of them also on generated states and depth. Per-model results are in `results/compare/`. See [docs/benchmarks.md](docs/benchmarks.md) for the full breakdown.

## Quickstart

Install `warpspec` and `tla-gpu-gen` (Linux x86_64/aarch64, macOS Apple silicon). Checking a spec compiles generated Rust with `cargo`, so you need a Rust toolchain (1.89+) and a C compiler. `install.sh` puts both binaries in `~/.local/bin` (`--to DIR` to change it, `--skill-dir ~/.claude/skills` to install the agent skill). npm ships the same binaries, so `npx warpspec check Spec.tla` runs without a global install:

```bash
curl -LSfs https://github.com/praveenperera/warpspec/releases/latest/download/install.sh | sh
# or with npm:            npm install -g warpspec
# or with cargo-binstall: cargo binstall --git https://github.com/praveenperera/warpspec warpspec && cargo binstall --git https://github.com/praveenperera/warpspec tla-gpu-gen
# or from a checkout:     cargo install --path cli && cargo install --path gen
```

Then check a spec. The config defaults to the `.cfg` beside the spec, and `CommunityModules`, `TLCExt`, and `Randomization` are built into the generator:

```bash
warpspec check specs/lamport_mutex/MCLamportMutex.tla
warpspec check specs/ewd998/EWD998.tla specs/ewd998/EWD998_N3_safety.cfg
```

```
Model checking completed. No error has been found.
2729079 states generated, 724274 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 61.
```

`warpspec check` compiles the spec into a cached native runner under `~/.cache/warpspec`. The first run builds shared driver dependencies; after that, a new spec compiles in a couple of seconds and an unchanged one starts immediately. On safety or deadlock violations, it prints a shortest counterexample trace; on liveness violations, the lasso's states as TLC prints them, ending in `Back to state N` or `Stuttering`. Exit codes follow TLC (`0` clean, `11` deadlock, `12` safety violation, `13` liveness violation, `1` tool or build error). Pass `--json` for machine-readable output, or use [skills/warpspec/SKILL.md](skills/warpspec/SKILL.md) with a coding agent.

| Flag | |
|---|---|
| `--cpu`, `--gpu` | Pick the driver (defaults to GPU when CUDA and `cuda-oxide` are installed, CPU otherwise) |
| `--threads N\|auto` | CPU threads (default: one per core) |
| `--slots N`, `--compact BUCKETS` | Fingerprint table size (8 bytes/slot, `2^27` default) or compact table (~6 bytes/state); both take `2^k` |
| `--frontier N` | GPU frontier buffer size in states per buffer (`2^24` default; also sizes the candidate buffer with `--compact`); takes `2^k` |
| `--spill DIR`, `--spill-ram BYTES` | With `--compact`: once the visited set or frontier outgrows the compact table (on the GPU, device memory), keep the rest in host memory (`--spill-ram`; on Linux it defaults to half the available memory, elsewhere it is required) and then in files under `DIR`; counts match the run without it, and it is off by default |
| `--lib DIR`, `--int-bits N` (1 to 32), `--skip-liveness` | Generator options |
| `--no-trace`, `--trace-limit N` | Skip counterexample traces and lassos, or cap the states a trace search keeps |
| `--json` | Emit one JSON object on stdout |
| `--cache-dir DIR`, `--no-cache`, `--build-only` | Override cache directory (`WARPSPEC_CACHE_DIR`), skip caching, or build without running |

`warpspec gen Spec.tla Spec.cfg Out.rs` writes only the generated Rust.

A GPU check needs an NVIDIA GPU, a CUDA 12.8+ driver, and `cuda-oxide` (`cargo xtask build install-oxide`). The first GPU run compiles the spec's kernels to PTX, which can take a few minutes for large models. To prebuild PTX on a machine without a GPU, run `WARPSPEC_ARCH=sm_120 warpspec check --gpu --build-only Spec.tla`.

A remote GPU service for checking without a local GPU is in [remote/](remote/README.md), but it is not hosted yet. Its client flag, `warpspec check --remote [--remote-url URL] [--gpu-tier l40s|h100]`, exists only in a CLI built with the non-default `remote` feature (`cargo install --path cli --features remote`) and needs the address of a gateway you deploy yourself.

[docs/architecture.md](docs/architecture.md) covers the generator, drivers, PTX builds, and repository layout.

## Limitations

- Liveness properties, fairness (`WF`/`SF`), and action properties run on the CPU only and hold the state graph in RAM. A liveness violation prints the lasso the search found, which is not always the shortest. GPU runs check safety only (`--skip-liveness`). Liveness under `SYMMETRY`, `VIEW`, and temporal formulas outside the supported fragment ([docs/architecture.md](docs/architecture.md#liveness)) are refused.
- The generator has no SANY front end yet (`syntax/` is a Rust port of SANY's parser and semantic checks that `gen/` does not use yet; see [docs/syntax.md](docs/syntax.md)). Each variable needs a type from a `TypeOK`-style `x \in S` invariant or from its `Init` values.
- The visited set and frontier must fit in GPU memory, or in RAM on the CPU. A GPU level wider than the frontier stops with a hint to raise `--frontier`.
- Unsupported constructs fail at generation time; full tables and out-of-range values stop the run.

## License

Copyright 2026 Praveen Perera. Licensed under the [Apache License, Version 2.0](LICENSE). Bundled TLA+ modules (`gen/modules/`), copied `tlaplus/Examples` specs, and the `cuda-rust` code in the committed PTX keep their own licenses; see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/logo-light.svg">
    <img alt="warpspec" src="assets/logo-light.svg" width="377">
  </picture>
</p>

An explicit-state model checker for TLA+. `warpspec` compiles a spec and its TLC config into a native model and searches every reachable state on all CPU cores, on an Apple silicon GPU through Metal, or on an NVIDIA GPU. It reports TLC's distinct states, generated states and search depth, and exits with TLC's exit codes. It is in early alpha (v0.2.0), so the CLI, the generated code and the supported TLA+ subset are still changing.

## Install

Prebuilt `warpspec` and `tla-gpu-gen` binaries ship for:

- Linux x86_64 and aarch64 (glibc 2.28 or newer)
- macOS on Apple silicon (arm64) and Intel (x86_64)
- Windows x64

```bash
# Linux and macOS: installs both binaries into ~/.local/bin
curl -LSfs https://github.com/praveenperera/warpspec/releases/latest/download/install.sh | sh
```

```powershell
# Windows x64 (PowerShell): installs both binaries into ~\.local\bin
& ([scriptblock]::Create((irm https://github.com/praveenperera/warpspec/releases/latest/download/install.ps1)))
```

```bash
# npm (Node 18 or newer)
npm i -g warpspec
npx warpspec check Spec.tla        # or run it without installing

# cargo-binstall: install both binaries, warpspec and tla-gpu-gen (one per call)
cargo binstall --git https://github.com/praveenperera/warpspec warpspec
cargo binstall --git https://github.com/praveenperera/warpspec tla-gpu-gen

# from source (stable Rust; the Cranelift dependency needs 1.97 or newer)
cargo install --locked --git https://github.com/praveenperera/warpspec warpspec tla-gpu-gen
```

`install.sh` takes `--to DIR` to pick the install directory and `--skill-dir DIR` (such as `~/.claude/skills`) to install the [agent skill](skills/warpspec/SKILL.md) too; `install.ps1` takes `-To` and `-SkillDir`.

### What a check needs

| Check | Needs |
|---|---|
| CPU (the default without a usable GPU) | Nothing else. The model is compiled in-process with the Cranelift JIT, liveness `PROPERTIES` included, with no Rust toolchain or C compiler |
| Apple silicon GPU | macOS 15 or later. The model is lowered to Metal and compiled in-process, with no Rust toolchain or Xcode |
| NVIDIA GPU | Only the NVIDIA driver. warpspec writes the kernels as PTX itself for `sm_70` and newer. `--simulate`, older GPUs and the models the PTX emitter refuses compile with NVRTC instead, which `warpspec install-nvrtc` (or `--install-nvrtc`) downloads from NVIDIA when no CUDA toolkit has it. A counterexample trace after an NVIDIA search is rebuilt by the rustc runner, so it needs a stable Rust toolchain; without one the violation is still reported, without a trace |
| `--cpu-backend rustc`, or a model the JIT cannot run yet | A stable Rust toolchain from [rustup.rs](https://rustup.rs). These are models with a `VIEW`, a `CONSTRAINT` or `ACTION_CONSTRAINT` whose pruned states still have invariants or properties to check (as TLC checks them), a state wider than 64 words, or liveness atoms the lowering cannot translate. On Windows the rustc runner also needs the Visual Studio C++ build tools. Without `cargo` on `PATH`, such a check stops and says why it needs Rust |

## Quickstart

From a checkout of this repository, check the agent skill's example lock across three processes:

```bash
warpspec check skills/warpspec/examples/Lock.tla
```

```
warpspec 0.2.0: checking Lock.tla with Lock.cfg on the CPU (24 threads) with the Cranelift JIT
Model checking completed. No error has been found.
49 states generated, 20 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 5.
```

The cfg defaults to the `.cfg` beside the spec, so `warpspec check Spec.tla Other.cfg` picks another. `CommunityModules`, `TLCExt` and `Randomization` are built in, and `--lib DIR` adds a directory of extra modules. The front end is a pure-Rust port of SANY ([docs/syntax.md](docs/syntax.md)), so a spec SANY rejects is reported with SANY's message and location, and no Java is needed.

Pass `--json` for one machine-readable object on stdout, or give a coding agent [skills/warpspec/SKILL.md](skills/warpspec/SKILL.md). Without `--cpu` or `--gpu`, a check runs on the GPU when there is one and the model can run there, and on the CPU otherwise, with a note listing what kept it off the GPU.

Invariant, deadlock and `[][A]_v` violations print a shortest counterexample, and liveness violations print the lasso's stem and cycle. Each state prints through the cfg's `ALIAS` when it names one, as TLC prints it. `VIEW` (fingerprints taken over the view, safety only) and `SYMMETRY` are supported. Liveness under `SYMMETRY` is checked over every state, so its verdict is that of the spec without the symmetry, with a note saying so.

### TLC's command line

`warpspec tlc` takes TLC's own options, prints TLC's messages in TLC's order (framed with TLC's message codes under `-tool`) and exits with TLC's codes, so scripts and tools written for `java tlc2.TLC` can run warpspec instead:

```bash
warpspec tlc -workers auto -config MC.cfg MySpec.tla
warpspec tlc -help
```

### `warpspec check` options

| Flag | |
|---|---|
| `--cpu`, `--gpu` | Pick the CPU, or the GPU (Metal on macOS, otherwise NVIDIA GPU 0); `--gpu` stops with the reasons when the model cannot run there |
| `--cpu-backend auto\|jit\|c\|rustc` | What compiles a CPU check's model (`WARPSPEC_CPU_BACKEND`); `auto` takes the Cranelift JIT and falls back, with a note, for a model it cannot run |
| `--threads N\|auto` | CPU threads (default: one per core) |
| `--simulate` | Walk random behaviors instead of every state, as TLC's `-simulate` does, with `--num-traces N` (default 10000), `--depth N` (default 100) and `--seed N`; runs on the GPU when the model can, else on the CPU |
| `--dfid MAX_DEPTH` | Depth-first iterative deepening over behaviors of at most `MAX_DEPTH` states, as TLC's `-dfid` does (CPU) |
| `--continue` | Keep searching past violations, then report each failure with a shortest trace, as TLC's `-continue` does (CPU) |
| `--checkpoint DIR`, `--recover DIR` | Save the CPU search every `--checkpoint-interval` seconds (default 300) and on Ctrl-C or SIGTERM (exit 3); resume it with `--recover DIR` |
| `--slots N`, `--compact BUCKETS` | A fixed fingerprint table (8 bytes a slot), or a compact visited set (about 6 bytes a state); without either, the CPU table grows as needed and spills to disk past half the available memory |
| `--compact BUCKETS --spill DIR` | Move the visited set and frontier into host memory and then files under `DIR` once they outgrow the compact set or GPU memory (`--spill-ram BYTES` caps the host memory) |
| `--frontier N` | GPU frontier buffer size, in states |
| `--coverage`, `--dump-dot PATH` | Per-action generated and new state counts, as TLC's `-coverage` reports them, or the state graph as Graphviz DOT (CPU) |
| `--skip-liveness`, `--no-deadlock` | Skip liveness, initial-state and `[][A]_v` `PROPERTY` checks, or turn deadlock checking off at run time |
| `--no-trace`, `--trace-limit N` | Skip counterexample reconstruction, or cap the states its search keeps |
| `--lib DIR`, `--int-bits N` | Extra module directory (repeatable), or the bits for an integer no bound covers (1 to 32) |
| `--install-nvrtc` | Download NVRTC without asking when an NVIDIA check needs it |
| `--json` | Print one JSON object on stdout |
| `--cache-dir DIR`, `--no-cache`, `--build-only` | Override the cache (`WARPSPEC_CACHE_DIR`; default `~/.cache/warpspec`, or `%LOCALAPPDATA%\warpspec` on Windows), skip it, or build without searching |

`warpspec gen Spec.tla Spec.cfg Out.rs` writes only the generated Rust model, to see how a spec was lowered.

### Exit codes

`warpspec check` and `warpspec tlc` exit with TLC's codes:

| Exit | Outcome |
|---:|---|
| 0 | No error |
| 3 | A `--checkpoint` run paused by Ctrl-C or SIGTERM; resume it with `--recover` |
| 10 | An `ASSUME` that is false, not a Boolean, or raises an error |
| 11 | Deadlock |
| 12 | An invariant, or a `[]P` `PROPERTY`, violated |
| 13 | A temporal `PROPERTY` violated, or a `PROPERTY` that fails in an initial state or on a step (`[][A]_v`, printed with a counterexample trace unless the failing step leads into a state a `CONSTRAINT` prunes) |
| 75 | An error evaluating an action or computing a successor, including a value outside its inferred type |
| 76 | An error evaluating an invariant |
| 150 | A spec SANY rejects, or a missing spec file |
| 151 | A cfg TLC rejects: malformed, missing, or naming what the spec does not define |
| 1 | Anything else that stopped the check: a usage error, an unsupported construct, a full table, a build failure |

Four differences from TLC remain: a failed `Assert` in an action exits 75 where TLC exits 14, an error evaluating Init exits 1 where TLC exits 75, an error evaluating a `[][A]_v` property exits 76 where TLC exits 14, and `--continue` exits with its highest-ranked failure's code where TLC exits 0. See [Exit codes and TLC's command line](docs/architecture.md#exit-codes-and-tlcs-command-line).

## Benchmarks

Search time on one machine with an NVIDIA RTX 5090 (32 GB) and an Intel Core Ultra 7 270K Plus (24 cores). CPU is the generated checker on 24 threads and GPU is the RTX 5090, each the median search time of 2 to 6 runs without compile, allocation or module load. TLC 1.8.0 is a single run's reported total wall time with 24 workers. These numbers were measured with the earlier rustc-compiled CPU runner and Rust-compiled GPU kernels, which the Cranelift JIT and direct PTX now replace by default. The state counts match TLC's wherever TLC has them.

| Model | Distinct states | TLC (24 workers) | CPU (24 threads) | GPU (RTX 5090) |
|---|---:|---:|---:|---:|
| EWD998, N = 4 | 248,006,200 | 401.5 s | 5.93 s | 0.121 s |
| LamportMutex, N = 4, maxClock = 5 | 561,679,480 | 1,824 s | 16.55 s | 0.473 s |
| PaxosCommit, RM = 3, 3 acceptors | 1,357,590,081 | 4 h 40 min | 74.9 s | 3.65 s |
| KeyValueStore `MCKVSSafetyLarge` (SYMMETRY) | 594,616,815 | not run | not run | 3.93 s |
| EWD998, N = 4, pending ≤ 5, compact visited set | 2,127,805,446 | not run | not run | 3.91 s |

The last two models don't fit the CPU checker's table on this machine, and their counts come from repeated GPU runs that agree (KeyValueStore matches TLC exactly on its smaller configurations). On an Apple M4 Pro, Metal searches PaxosCommit RM = 3 in 13.86 s. [docs/benchmarks.md](docs/benchmarks.md) has the full counts, the Metal and liveness tables, the methodology and the GPU verification runs.

## tlaplus/Examples

Of the 191 exhaustive-search models in [tlaplus/Examples](https://github.com/tlaplus/Examples), 160 generate. 141 of those match TLC's distinct states, generated states and depth exactly, 14 stop on the same invariant or property TLC reports violated, and 5 have no comparable TLC result. None gives a count or verdict that differs from TLC's. Of the other 31, 26 are refused at generation, naming the construct, and 5 time out in the generator. Per-model results are in `results/gen/sweep-check.tsv`, and [docs/benchmarks.md](docs/benchmarks.md#tlaplusexamples-coverage) has the breakdown.

## Limitations

- Each variable needs a finite type, from a `TypeOK`-style `x \in S` invariant or inferred from its `Init` values and widened by `Next`. A value outside its type stops the run as an encoding overflow rather than being checked wrongly.
- Unsupported constructs stop at generation with the construct named, and full tables stop the run. The visited set and frontier must fit in GPU memory or RAM unless `--spill` (or, on the CPU, the auto-sized table) moves them to disk.
- Liveness runs on the CPU and on Metal and holds the state graph in memory. NVIDIA GPUs check safety, and the default backend runs a model with liveness `PROPERTIES` on the CPU. Liveness under `VIEW` is refused.
- The GPU runs the plain breadth-first search and `--simulate`. `--continue`, `--dfid`, `--checkpoint`, `--coverage`, `--dump-dot`, `VIEW`, TLC's runtime operators (`TLCGet`, `TLCSet`, `Print`) and checks on states a `CONSTRAINT` prunes run on the CPU.
- `POSTCONDITION` and TLC's state counters such as `TLCGet("distinct")` are refused.

[docs/architecture.md](docs/architecture.md) covers the generator, the backends, the front end and the repository layout.

## License

Copyright 2026 Praveen Perera. Licensed under the [Apache License, Version 2.0](LICENSE). Bundled TLA+ modules (`gen/modules/`), the SANY port, copied `tlaplus/Examples` specs and the committed PTX keep their own licenses; see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

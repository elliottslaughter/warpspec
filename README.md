<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/logo-light.svg">
    <img alt="warpspec" src="assets/logo-light.svg" width="377">
  </picture>
</p>

An explicit-state model checker for TLA+. `warpspec` compiles a spec and its TLC config into a native model and searches every reachable state on all CPU cores, on an Apple silicon GPU through Metal, or on an NVIDIA GPU. It reports TLC's distinct states, generated states and search depth, and exits with TLC's exit codes. It is in early alpha (v0.2.1), so the CLI, the generated code and the supported TLA+ subset are still changing.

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

# from source (stable Rust; the Cranelift dependency needs 1.97 or newer)
cargo install --locked --git https://github.com/praveenperera/warpspec warpspec tla-gpu-gen
```

`install.sh` takes `--to DIR` to pick the install directory and `--skill-dir DIR` (such as `~/.claude/skills`) to install the [agent skill](skills/warpspec/SKILL.md) too; `install.ps1` takes `-To` and `-SkillDir`.

### GitHub Actions

The repository is also an action that installs the release binaries on Linux, macOS and Windows runners, checks them against the release's SHA-256, and puts `warpspec` on `PATH`:

```yaml
- uses: praveenperera/warpspec@v0.3.0
  with:
    args: check specs/Spec.tla --cpu
```

Leave out `args` to only install, and run `warpspec` in later steps. See [docs/github-action.md](docs/github-action.md) for the inputs and outputs.

### What a check needs

| Check | Needs |
|---|---|
| CPU (the default without a usable GPU) | Nothing else. The model is compiled in-process with the Cranelift JIT, liveness `PROPERTIES` included, with no Rust toolchain or C compiler |
| Apple silicon GPU | macOS 15 or later. The model is lowered to Metal and compiled in-process, with no Rust toolchain or Xcode |
| NVIDIA GPU | Only the NVIDIA driver. warpspec writes the kernels as PTX itself for `sm_70` and newer, `--simulate`'s included. Older GPUs and the models the PTX emitter refuses compile with NVRTC instead, which `warpspec install-nvrtc` (or `--install-nvrtc`) downloads from NVIDIA when no CUDA toolkit has it. |
| `--cpu-backend rustc`, or a model the JIT cannot run yet | A stable Rust toolchain from [rustup.rs](https://rustup.rs). These are models with a `VIEW`, a state wider than 64 words, or liveness atoms the lowering cannot translate. On Windows the rustc runner also needs the Visual Studio C++ build tools. Without `cargo` on `PATH`, such a check stops and says why it needs Rust |

`warpspec doctor` (or `warpspec doctor --json`) reports what this machine has: warpspec and `tla-gpu-gen` with their versions and paths, CPU cores and whether Cranelift compiles for them, the GPU (Metal on macOS; the NVIDIA driver and NVRTC elsewhere), `cargo` and `rustc` if installed, and the cache directory. It prints a hint for each problem it finds. It exits 0 when CPU checks can run, which needs no GPU and no Rust toolchain, and exits 1 only when `tla-gpu-gen` is missing or broken or the cache directory is not writable.

## Quickstart

From a checkout of this repository, check the agent skill's example lock across three processes:

```bash
warpspec check skills/warpspec/examples/Lock.tla
```

```
warpspec 0.2.1: checking Lock.tla with Lock.cfg on the CPU (24 threads) with the Cranelift JIT
Model checking completed. No error has been found.
49 states generated, 20 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 5.
```

The cfg defaults to the `.cfg` beside the spec, so `warpspec check Spec.tla Other.cfg` picks another. `CommunityModules`, `TLCExt` and `Randomization` are built in, and `--lib DIR` adds a directory of extra modules. The front end is a pure-Rust port of SANY ([docs/syntax.md](docs/syntax.md)), so a spec SANY rejects is reported with SANY's message and location, and no Java is needed.

Pass `--json` for one machine-readable object on stdout, or give a coding agent [skills/warpspec/SKILL.md](skills/warpspec/SKILL.md). The object carries a `schema_version`, and [docs/schema/check-v1.json](docs/schema/check-v1.json) is its JSON Schema: every field, its type and when it is null.

A search that runs longer than 2 seconds shows its progress on stderr: the depth, the states generated and distinct, the states left on the queue and the rate, redrawn in place each second on a terminal and printed as a line every 10 seconds otherwise. `--json` and `--quiet` turn it off, and `WARPSPEC_PROGRESS_INTERVAL=SECS` changes how often it shows. Without `--cpu` or `--gpu`, a check runs on the GPU when there is one and the model can run there, and on the CPU otherwise, with a note listing what kept it off the GPU.

Invariant, deadlock and `[][A]_v` violations print a shortest counterexample, and liveness violations print the lasso's stem and cycle. Each state prints through the cfg's `ALIAS` when it names one, as TLC prints it. `VIEW` (fingerprints taken over the view, safety only) and `SYMMETRY` are supported. Liveness under `SYMMETRY` is checked over every state, so its verdict is that of the spec without the symmetry, with a note saying so. `--unsafe-symmetry-liveness` checks it over the symmetry-reduced graph as TLC does instead: up to N! fewer states, but like TLC it can miss a violation or report one no behavior has (a `PROPERTY` that needs a tableau, such as `P ~> Q`, is still checked over every state).

### TLC's command line

`warpspec tlc` takes TLC's own options, prints TLC's messages in TLC's order (framed with TLC's message codes under `-tool`), with TLC's `Progress(...)` reports as a long search runs, 3 seconds in and then every minute as TLC prints them, and exits with TLC's codes, so scripts and tools written for `java tlc2.TLC` can run warpspec instead:

```bash
warpspec tlc -workers auto -config MC.cfg MySpec.tla
warpspec tlc -help
```

Under `SYMMETRY`, `warpspec tlc` checks temporal `PROPERTIES` over the reduced graph as TLC does, with TLC's warning that this can miss violations. Its one option of its own, `--sound-symmetry-liveness`, checks them over every state as `warpspec check` does.

### SANY and `java` command lines

`warpspec sany` parses and checks specs as SANY does, in-process with no Java: syntax, module resolution, names, arities and levels. Modules resolve as they do for `warpspec check`, from the spec's directory, then `--lib DIR` directories, then the directories in `TLA_PATH` (read by `warpspec sany` only, not by `warpspec check` or `warpspec java`). Specs are checked in order, stopping at the first one rejected. Errors and warnings go to stderr as `FILE:LINE:COL`, so an accepted spec prints nothing unless it has warnings; `--json` prints one object on stdout instead. The exit codes are SANY's `-error-codes` codes: 0 when every spec is accepted, 4 for a semantic or level error, and 255 for a missing spec or a parse error.

`warpspec java` stands in for `java` when a script or editor runs the TLA+ tools. It skips JVM options such as `-XX:+UseParallelGC`, and looks up specs and modules as the Java tools do: in the working directory, then (TLC only) the spec's directory, then the last `-DTLA-Library=DIRS`, then `tla2sany/StandardModules` under each `-cp` directory. It runs `tlc2.TLC` as `warpspec tlc`, `tla2sany.SANY` as `warpspec sany`, which also prints SANY's banner and progress lines there, and `pcal.trans` as `warpspec pcal`. An unknown JVM option, or any other main class, exits 1 with an error:

```bash
warpspec sany --lib modules/ MySpec.tla
warpspec java -XX:+UseParallelGC -cp tla2tools.jar tlc2.TLC -config MC.cfg MySpec.tla
warpspec java -cp tla2tools.jar tla2sany.SANY MySpec.tla
warpspec java -cp tla2tools.jar pcal.trans -wf MySpec.tla
```

### `warpspec check` options

| Flag | |
|---|---|
| `--cpu`, `--gpu` | Pick the CPU, or the GPU (Metal on macOS, otherwise NVIDIA GPU 0); `--gpu` stops with the reasons when the model cannot run there |
| `--cpu-backend auto\|jit\|rustc` | What compiles a CPU check's model (`WARPSPEC_CPU_BACKEND`); `auto` takes the Cranelift JIT and falls back, with a note, for a model it cannot run |
| `--threads N\|auto` | CPU threads (default: one per core) |
| `--simulate` | Walk random behaviors instead of every state, as TLC's `-simulate` does, with `--num-traces N` (default 10000), `--depth N` (default 100) and `--seed N`; runs on the GPU when the model can, else on the CPU |
| `--dfid MAX_DEPTH` | Depth-first iterative deepening over behaviors of at most `MAX_DEPTH` states, as TLC's `-dfid` does (CPU) |
| `--continue` | Keep searching past violations, then report each failure with a shortest trace, as TLC's `-continue` does (CPU) |
| `--checkpoint DIR`, `--recover DIR` | Save the CPU search every `--checkpoint-interval` seconds (default 300) and on Ctrl-C or SIGTERM (exit 3); resume it with `--recover DIR` |
| `--slots N`, `--compact BUCKETS` | A fixed fingerprint table (8 bytes a slot), or a compact visited set (about 6 bytes a state); without either, the table grows as needed (on the CPU it also spills to disk past half the available memory) |
| `--compact BUCKETS --spill DIR` | Move the visited set and frontier into host memory and then files under `DIR` once they outgrow the compact set or GPU memory (`--spill-ram BYTES` caps the host memory) |
| `--spill DIR` without `--compact` | Keep the CPU liveness pass's state graph and products within `--spill-ram BYTES` (default: half the available memory) and the rest in files under `DIR`. Without it the pass spills on its own under the cache's `spill` directory past three quarters of the available memory, or past `WARPSPEC_LIVE_SPILL_RAM` bytes when set. Verdicts, counts and lassos are the same either way |
| `--frontier N` | A fixed GPU frontier buffer size, in states; without it the frontiers grow as levels widen |
| `--gpu-device N` | The NVIDIA GPU to check on, numbered as CUDA numbers them after `CUDA_VISIBLE_DEVICES` (default 0) |
| `--coverage`, `--dump-dot PATH`, `--dump-states PATH` | Per-action generated and new state counts, as TLC's `-coverage` reports them, the state graph as Graphviz DOT, or every state as TLC's `-dump` writes them (CPU) |
| `--dump-trace-json PATH`, `--dump-trace-tla PATH`, `--diff-trace` | Write the counterexample as TLC's `-dumpTrace json` or `tla` does, or print each trace state with only what changed, as `-difftrace` does |
| `--skip-liveness`, `--no-deadlock` | Skip liveness, initial-state and `[][A]_v` `PROPERTY` checks, or turn deadlock checking off at run time |
| `--unsafe-symmetry-liveness` | Under `SYMMETRY`, check temporal `PROPERTIES` over the symmetry-reduced graph as TLC does, not over every state: faster, but it can miss a violation or report one no behavior has (CPU) |
| `--no-trace`, `--trace-limit N` | Skip counterexample reconstruction, or cap the states its search keeps |
| `--lib DIR`, `--int-bits N` | Extra module directory (repeatable), or the bits for an integer no bound covers (1 to 32) |
| `--intern-wide-sets` | Hold a set variable whose type is inferred from Init and Next, and too wide for a bitset, as interned handles rather than a sparse set (CPU only). A check retries with it on its own after such a set's encoding overflow (below); pass it with `--build-only` or `--checkpoint` to get that model directly |
| `--max-code-mb MB`, `--max-temps N` | The generator's limits: the most generated Rust (default 16 MB), past which the widest set variable is held as interned handles, and the most temporaries staging makes (default 4,000,000). 0 removes either; `warpspec tlc` takes both too. A model refused at the code limit says how large its code was and which `--max-code-mb` lets it through, and the staging limit's error names `--max-temps` |
| `--tlc-ints` | TLC's 32-bit integers: an integer no bound covers is encoded out to TLC's range, an overflow, `0^0` or a negative exponent is reported as TLC reports it (`Overflow when computing 2147483647+1`) with TLC's exit code, and a numeral past TLC's range is TLC's error; `warpspec tlc` always does this |
| `--install-nvrtc` | Download NVRTC without asking when an NVIDIA check needs it |
| `--json` | Print one JSON object on stdout ([schema](docs/schema/check-v1.json)) |
| `--quiet`, `-q` | Print no notes and no live progress on stderr |
| `--cache-dir DIR`, `--no-cache`, `--build-only` | Override the cache (`WARPSPEC_CACHE_DIR`; default `~/.cache/warpspec`, or `%LOCALAPPDATA%\warpspec` on Windows), skip it, or build without searching |

`warpspec gen Spec.tla Spec.cfg Out.rs` writes only the generated Rust model, to see how a spec was lowered.

#### Retrying a wide inferred set's overflow

A set variable that no invariant types gets its type from the values Init and Next store into
it. Once those values are too many for a bitset (4096), the set is packed as a sparse set over
the values listed so far, and that listing stops widening, so a value Next derives later may
not fit and the search stops with an encoding overflow (exit 75) that TLC does not see. When a
check's search stops on an encoding overflow (under `--continue`, when one is among the
failures found) and the generator left such a set sparse, warpspec generates the model again
with `--intern-wide-sets`, builds it, and searches again from the start with the same options
and the same `--seed`. This applies to exhaustive, `--dfid` and `--simulate` checks and to
`warpspec tlc`. Any other result is final.

- The retry's result is kept only when it is better than the first search's. The first
  search's result stands when the retry cannot generate, build or run, generates the same
  model because none of the sets can be held as handles, stops on an encoding overflow too
  (holding a set as handles can cost another variable its narrower encoding), or, under
  `--continue`, does not find a failure the first search found.
- The second generation replays the first one's record of the files the ASSUMEs and constants
  read and wrote, the processes they ran and the `JavaTime` they read, so it does not run the
  processes, write the files or print again, and it computes the same constants.
- The report says that the check retried, after which overflow (action or invariant, states
  and depth), which sets the retry held as handles, and why a retry was not kept; `--json`
  reports this as `wide_set_retry`, null for a check that did not retry. Unless `--quiet`,
  stderr announces the retry. Timings and counts are those of the search whose result the
  report keeps, except `timings.total_s`, which covers both. A simulation's `--replay` advice
  adds `--intern-wide-sets` when the behavior is the retry's.
- A check that does not retry reports as before: the generator tells warpspec of such sets
  apart from its notes.
- The two generations have separate cache keys, so a later check finds both models cached.
- A retry costs a second generation, build and search on top of the first. A check with
  `--intern-wide-sets`, `--checkpoint` or `--recover` never retries, since a checkpoint holds
  states in one model's layout: pass the flag from the first run of such a search, and again
  on recovery.

### The cache

`warpspec cache` works on the same cache directory as `check` and also takes `--cache-dir DIR` and `--json`:

- `warpspec cache status` prints the path, the total size, the size of each area (models, build directories, runtime sources, GPU kernels, NVRTC, scratch, locks), the number of entries, and the oldest and newest entry times.
- `warpspec cache clean` deletes everything warpspec wrote except the NVRTC it downloaded. `--models`, `--target` and `--nvrtc` delete only those areas, and `--all` deletes NVRTC too. It deletes only entries whose names match what warpspec writes, so lock files and anything else in the cache directory stay, even if `--cache-dir` points somewhere else by mistake. A cache directory that does not exist is not an error, and a path that is not a directory is.
- `warpspec cache prune --max-age DAYS` or `--max-bytes BYTES` (such as `2G`) deletes generated models, least recently used first, until the rest fit the limit. `--dry-run` lists them without deleting anything.

Every `warpspec` process that uses the cache, such as a running check or `install-nvrtc`, holds a shared lock on `cache.lock` in it. `clean` and `prune` need that lock to themselves, so while anything else holds it they delete nothing and exit 1 with a message saying the cache is in use. `clean` also skips `nvrtc/` while an NVRTC install holds `nvrtc/install.lock`, and exits 1 after cleaning the other areas.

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
| 14 | An `Assert` whose first argument is FALSE, evaluating an action or a `[][A]_v` property |
| 75 | An error evaluating Init or an action, or computing a successor, including a value outside its inferred type, or an invariant on an initial state |
| 76 | An error evaluating an invariant on a later state |
| 255 | Another error evaluating a `[][A]_v` property, such as a division by zero |
| 150 | A spec SANY rejects, or a missing spec file |
| 151 | A cfg TLC rejects: malformed, missing, or naming what the spec does not define |
| 1 | Anything else that stopped the check: a usage error, an unsupported construct, a full table, a build failure |

`warpspec tlc -continue` exits 0 after invariant violations, as TLC does, and with the code of a deadlock or error that stopped it; `warpspec check --continue` exits with its highest-ranked failure's code. Differences from TLC remain: a division by zero in an action exits 75 where TLC exits 255 (TLC exits 75 for an action's other errors, such as a function applied outside its domain, and the generated checks do not tell them apart), and a false `Assert` in an invariant under `-continue` exits 76 where TLC exits 14. See [Exit codes and TLC's command line](docs/architecture.md#exit-codes-and-tlcs-command-line).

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

Of the 191 exhaustive-search models in [tlaplus/Examples](https://github.com/tlaplus/Examples), 153 generate. 136 of those match TLC's distinct states, generated states and depth exactly, 13 stop on the same invariant or property TLC reports violated, and 4 have no comparable TLC result. None gives a count or verdict that differs from TLC's. Of the other 38, 29 are refused at generation, naming the construct, and 9 time out in the generator. Per-model results are in `results/gen/sweep-check.tsv`, and [docs/benchmarks.md](docs/benchmarks.md#tlaplusexamples-coverage) has the breakdown.

## Limitations

- Each variable needs a finite type, from a `TypeOK`-style `x \in S` invariant or inferred from its `Init` values and widened by `Next`. A value outside its type stops the run as an encoding overflow rather than being checked wrongly.
- Unsupported constructs stop at generation with the construct named, and full tables stop the run. The visited set and frontier must fit in GPU memory or RAM unless `--spill` (or, on the CPU, the auto-sized table) moves them to disk.
- Liveness runs on the CPU, on Metal and on NVIDIA GPUs. A GPU holds the state graph in its memory; the CPU moves it to disk past its memory budget. On NVIDIA it needs the default direct PTX kernels: a model NVRTC compiles, a cfg with a `SYMMETRY`, a model that checks the states a `CONSTRAINT` prunes and a graph the GPU cannot hold check liveness on the CPU. Liveness under `VIEW` is refused.
- The GPU runs the plain breadth-first search and `--simulate`. `--continue`, `--dfid`, `--checkpoint`, `--coverage`, `--dump-dot`, `--dump-states`, `VIEW` and TLC's runtime operators (`TLCGet`, `TLCSet`, `Print`) run on the CPU, as do the checks on states a `CONSTRAINT` prunes in a model whose liveness `PROPERTIES` a GPU checks.
- `POSTCONDITION` and TLC's state counters such as `TLCGet("distinct")` are refused.

[docs/architecture.md](docs/architecture.md) covers the generator, the backends, the front end and the repository layout.

## License

Copyright 2026 Praveen Perera. Licensed under the [Apache License, Version 2.0](LICENSE). Bundled TLA+ modules (`gen/modules/`), the SANY port, copied `tlaplus/Examples` specs and the committed PTX keep their own licenses; see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

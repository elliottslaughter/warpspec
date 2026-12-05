# Command line

`warpspec --help` and `warpspec <command> --help` list every flag. This page covers what each command does and how it behaves.

- [`warpspec check`](#warpspec-check)
- [`warpspec tlc`](#warpspec-tlc)
- [`warpspec sany`](#warpspec-sany)
- [`warpspec java`](#warpspec-java)
- [`warpspec pcal` and `warpspec conform`](#warpspec-pcal-and-warpspec-conform)
- [`warpspec doctor`](#warpspec-doctor)
- [`warpspec cache`](#warpspec-cache)
- [Exit codes](#exit-codes)

## `warpspec check`

```bash
warpspec check Spec.tla [Spec.cfg]
```

The cfg defaults to the `.cfg` beside the spec. `CommunityModules`, `TLCExt` and `Randomization` are built in, and `--lib DIR` adds a directory of extra modules. The front end is a pure-Rust port of SANY ([syntax.md](syntax.md)), so a spec SANY rejects is reported with SANY's message and location, and no Java is needed.

Without `--cpu` or `--gpu`, a check runs on the GPU when there is one and the model can run there, and on the CPU otherwise, with a note listing what kept it off the GPU.

### What a check needs

| Check | Needs |
|---|---|
| CPU (the default without a usable GPU) | Nothing else. The model is compiled in-process with the Cranelift JIT, liveness `PROPERTIES` included, with no Rust toolchain or C compiler |
| Apple silicon GPU | macOS 15 or later. The model is lowered to Metal and compiled in-process, with no Rust toolchain or Xcode |
| NVIDIA GPU | Only the NVIDIA driver. warpspec writes the kernels as PTX itself for `sm_70` and newer, `--simulate`'s included. Older GPUs and the models the PTX emitter refuses compile with NVRTC instead, which `warpspec install-nvrtc` (or `--install-nvrtc`) downloads from NVIDIA when no CUDA toolkit has it |
| `--cpu-backend rustc`, or a model the JIT cannot run yet | A stable Rust toolchain from [rustup.rs](https://rustup.rs). These are models with a `VIEW`, a state wider than 64 words, or liveness atoms the lowering cannot translate. On Windows the rustc runner also needs the Visual Studio C++ build tools. Without `cargo` on `PATH`, such a check stops and says why it needs Rust |

### What runs where

- Each variable needs a finite type, from a `TypeOK`-style `x \in S` invariant or inferred from its `Init` values and widened by `Next`. A value outside its type stops the run as an encoding overflow rather than being checked wrongly. When that value is an integer or an unbounded sequence, `warpspec check` widens its encoding and checks again from scratch, and `--json` lists each step under `auto_widen`.
- Unsupported constructs stop at generation with the construct named, and full tables stop the run. The visited set and frontier must fit in GPU memory or RAM unless `--spill` (or, on the CPU, the auto-sized table) moves them to disk.
- Liveness runs on the CPU, on Metal and on NVIDIA GPUs. A GPU holds the state graph in its memory; the CPU moves it to disk past its memory budget. On NVIDIA it needs the default direct PTX kernels: a model NVRTC compiles, a cfg with a `SYMMETRY`, a model that checks the states a `CONSTRAINT` prunes and a graph the GPU cannot hold check liveness on the CPU. Liveness under `VIEW` is refused.
- The GPU runs the plain breadth-first search and `--simulate`. `--continue`, `--dfid`, `--checkpoint`, `--coverage`, `--dump-dot`, `--dump-states`, `VIEW` and TLC's runtime operators (`TLCGet`, `TLCSet`, `Print`) run on the CPU, as do the checks on states a `CONSTRAINT` prunes in a model whose liveness `PROPERTIES` a GPU checks. A model with `PROPERTIES` simulates on the CPU unless `--skip-liveness`.
- TLC's state counters while states are explored, such as `TLCGet("distinct")`, are refused. A `POSTCONDITION` reads the finished run's counters.

### Output

`--json` prints one object on stdout. It carries a `schema_version`, and [schema/check-v1.json](schema/check-v1.json) is its JSON Schema: every field, its type and when it is null.

A search that runs longer than 2 seconds shows its progress on stderr: the depth, the states generated and distinct, the states left on the queue and the rate. It redraws in place each second on a terminal and prints a line every 10 seconds otherwise. `--json` and `--quiet` turn it off, and `WARPSPEC_PROGRESS_INTERVAL=SECS` changes how often it shows.

### Counterexamples, VIEW and SYMMETRY

Invariant, deadlock and `[][A]_v` violations print a shortest counterexample, and liveness violations print the lasso's stem and cycle. Each state prints through the cfg's `ALIAS` when it names one, as TLC prints it.

`VIEW` (fingerprints taken over the view, safety only) and `SYMMETRY` are supported. Liveness under `SYMMETRY` is checked over every state, so its verdict is that of the spec without the symmetry, with a note saying so. `--unsafe-symmetry-liveness` checks it over the symmetry-reduced graph as TLC does instead: up to N! fewer states, but like TLC it can miss a violation or report one no behavior has. A `PROPERTY` that needs a tableau, such as `P ~> Q`, is still checked over every state.

### Options

| Flag | |
|---|---|
| `--cpu`, `--gpu` | Pick the CPU, or the GPU (Metal on macOS, otherwise NVIDIA GPU 0); `--gpu` stops with the reasons when the model cannot run there |
| `--cpu-backend auto\|jit\|rustc` | What compiles a CPU check's model (`WARPSPEC_CPU_BACKEND`); `auto` takes the Cranelift JIT and falls back, with a note, for a model it cannot run. `cranelift` is another name for `jit` |
| `--threads N\|auto` | CPU threads (default: one per core) |
| `--simulate` | Walk random behaviors instead of every state, as TLC's `-simulate` does, with `--num-traces N` (or `--traces`, default 10000), `--depth N` (default 100) and `--seed N`; runs on the GPU when the model can, else on the CPU. `--replay N` with `--seed` walks behavior `N` alone |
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
| `--seq-words N`, `--seq-cap-room` | The 64-bit words an unbounded sequence may fill (1 to 16), or room for one element past a CONSTRAINT's `Len(s) <= k` cap, so a successor the CONSTRAINT prunes keeps the element TLC still reads on it |
| `--no-auto-widen` | Stop on an encoding overflow instead of checking again with a wider `--int-bits`, `--seq-words` or `--seq-cap-room`; `--checkpoint` and `--recover` never widen |
| `--tlc-ints` | TLC's 32-bit integers: an integer no bound covers is encoded out to TLC's range, an overflow, `0^0` or a negative exponent is reported as TLC reports it (`Overflow when computing 2147483647+1`) with TLC's exit code, and a numeral past TLC's range is TLC's error; `warpspec tlc` always does this |
| `--install-nvrtc` | Download NVRTC without asking when an NVIDIA check needs it |
| `--json` | Print one JSON object on stdout ([schema](schema/check-v1.json)) |
| `--quiet`, `-q` | Print no notes and no live progress on stderr |
| `--cache-dir DIR`, `--no-cache`, `--build-only` | Override the cache (`WARPSPEC_CACHE_DIR`; default `~/.cache/warpspec`, or `%LOCALAPPDATA%\warpspec` on Windows), skip it, or build without searching |

`warpspec gen Spec.tla Spec.cfg Out.rs` writes only the generated Rust model, to see how a spec was lowered.

## `warpspec tlc`

`warpspec tlc` takes TLC's own options and prints TLC's messages in TLC's order, framed with TLC's message codes under `-tool`. It prints TLC's `Progress(...)` reports as a long search runs, 3 seconds in and then every minute, and exits with TLC's codes. Scripts and tools written for `java tlc2.TLC` can run it instead:

```bash
warpspec tlc -workers auto -config MC.cfg MySpec.tla
warpspec tlc -help
```

It always uses TLC's 32-bit integers (`--tlc-ints`). It runs `-coverage`, `-dump`, `-dump dot`, `-dumpTrace json|tla` and `-difftrace`; [architecture.md](architecture.md#exit-codes-and-tlcs-command-line) lists where its output differs from TLC's.

Under `SYMMETRY`, `warpspec tlc` checks temporal `PROPERTIES` over the reduced graph as TLC does, with TLC's warning that this can miss violations. Its one option of its own, `--sound-symmetry-liveness`, checks them over every state as `warpspec check` does.

## `warpspec sany`

```bash
warpspec sany --lib modules/ MySpec.tla
```

`warpspec sany` parses and checks specs as SANY does, in-process with no Java: syntax, module resolution, names, arities and levels. Modules resolve as they do for `warpspec check`: from the spec's directory, then `--lib DIR` directories, then the directories in `TLA_PATH`. Only `warpspec sany` reads `TLA_PATH`; `warpspec check` and `warpspec java` do not.

Specs are checked in order, stopping at the first one rejected. Errors and warnings go to stderr as `FILE:LINE:COL`, so an accepted spec prints nothing unless it has warnings; `--json` prints one object on stdout instead. The exit codes are SANY's `-error-codes` codes: 0 when every spec is accepted, 4 for a semantic or level error, and 255 for a missing spec or a parse error.

## `warpspec java`

`warpspec java` stands in for `java` when a script or editor runs the TLA+ tools:

```bash
warpspec java -XX:+UseParallelGC -cp tla2tools.jar tlc2.TLC -config MC.cfg MySpec.tla
warpspec java -cp tla2tools.jar tla2sany.SANY MySpec.tla
warpspec java -cp tla2tools.jar pcal.trans -wf MySpec.tla
```

It skips JVM options such as `-XX:+UseParallelGC`, and looks up specs and modules as the Java tools do: in the working directory, then (TLC only) the spec's directory, then the last `-DTLA-Library=DIRS`, then `tla2sany/StandardModules` under each `-cp` directory. It runs `tlc2.TLC` as `warpspec tlc`, `tla2sany.SANY` as `warpspec sany` (which also prints SANY's banner and progress lines there), and `pcal.trans` as `warpspec pcal`. An unknown JVM option, or any other main class, exits 1 with an error.

## `warpspec pcal` and `warpspec conform`

`warpspec pcal` translates PlusCal as pcal.trans does, with no Java; see [pcal.md](pcal.md). `warpspec conform Spec.tla Spec.cfg log.jsonl` checks that a log of a real system's execution is a behavior of the spec; see [conform.md](conform.md).

## `warpspec doctor`

`warpspec doctor` (or `warpspec doctor --json`) reports what this machine has: warpspec and `tla-gpu-gen` with their versions and paths, CPU cores and whether Cranelift compiles for them, the GPU (Metal on macOS; the NVIDIA driver and NVRTC elsewhere), `cargo` and `rustc` if installed, and the cache directory. It prints a hint for each problem it finds.

It exits 0 when CPU checks can run, which needs no GPU and no Rust toolchain, and exits 1 only when `tla-gpu-gen` is missing or broken or the cache directory is not writable.

## `warpspec cache`

`warpspec cache` works on the same cache directory as `check` and also takes `--cache-dir DIR` and `--json`.

- `warpspec cache status` prints the path, the total size, the size of each area (models, compiled CPU code, build directories, runtime sources, GPU kernels, NVRTC, scratch, locks), the compiled-code budget, the number of entries, and the oldest and newest entry times.
- `warpspec cache clean` deletes everything warpspec wrote except the NVRTC it downloaded. `--models`, `--code`, `--target` and `--nvrtc` delete only those areas, and `--all` deletes NVRTC too. It deletes only entries whose names match what warpspec writes, so lock files and anything else in the cache directory stay, even if `--cache-dir` points somewhere else by mistake. A cache directory that does not exist is not an error, and a path that is not a directory is.
- `warpspec cache prune --max-age DAYS` or `--max-bytes BYTES` (such as `2G`) deletes generated models and compiled CPU code, least recently used first, until the rest fit the limit. `--dry-run` lists them without deleting anything.

A CPU check keeps the code Cranelift compiled for each model in `code/`, so checking the same model again maps it instead of compiling it. `code/` keeps itself within 512 MiB, or `WARPSPEC_CODE_CACHE_MAX` (such as `2G`; `0` turns it off). Each new file removes the files an older `warpspec` or another CPU wrote, then the least recently used, and a check that finds its code reads that one file and nothing else.

### Locking

Every `warpspec` process that uses the cache, such as a running check or `install-nvrtc`, holds a shared lock on `cache.lock` in it. `clean` and `prune` need that lock to themselves, so while anything else holds it they delete nothing and exit 1 with a message saying the cache is in use. `clean` also skips `nvrtc/` while an NVRTC install holds `nvrtc/install.lock`, and exits 1 after cleaning the other areas.

## Exit codes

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

`warpspec tlc -continue` exits 0 after invariant violations, as TLC does, and with the code of a deadlock or error that stopped it; `warpspec check --continue` exits with its highest-ranked failure's code.

Differences from TLC remain. A division by zero in an action exits 75 where TLC exits 255 (TLC exits 75 for an action's other errors, such as a function applied outside its domain, and the generated checks do not tell them apart), and a false `Assert` in an invariant under `-continue` exits 76 where TLC exits 14. See [Exit codes and TLC's command line](architecture.md#exit-codes-and-tlcs-command-line).

`warpspec sany` uses SANY's codes ([above](#warpspec-sany)), and `warpspec conform` its own ([conform.md](conform.md)).

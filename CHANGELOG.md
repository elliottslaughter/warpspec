# Changelog

## Unreleased

- Metal now checks models with 128-bit integers, which the generator uses for a state variable that packs into more than 64 bits, such as a long sequence of records. MSL has no 128-bit type, so the prelude adds `ws_u128` and `ws_i128` (two 64-bit halves with wrapping arithmetic, shifts, division, comparisons and casts that match Rust's release builds). These models used to fall back to the CPU with a `wide_integer` note, and `--gpu` refused them. `VariantMsgs`, `DyadicMsgs` and `WideSeq` in `specs/regress` now match TLC's counts and traces on Metal.
- Metal checks now keep each kernel's compiled GPU code in an `MTLBinaryArchive` under the cache's `models/<key>/`, keyed by the program's MSL, the GPU and the OS build. A later check of the same model loads its pipelines instead of compiling them again, even when the OS's own shader cache has dropped them. On an M4 Pro with the OS cache cold, the 75,000-line `WideSeq` model's compile went from 134 s to 3.5 s, and `PaxosCommit_a4` from 0.4 to 0.8 s to 0.2 s. A file that will not load or cannot be written, or a pipeline Metal fails to build with the archive, only costs the reuse, and `--no-cache` skips the archive. Archives of other GPUs and OS builds stay in the cache directory, and `--simulate --build-only` now fills the archive and says so.
- Add `warpspec conform Spec.tla Spec.cfg log.jsonl`, which checks that a log of a real system's execution is a behavior of the spec. Each JSON line is a full or partial state (unmentioned variables match any value), flat or as `{"state": {...}, "action": "Send"}`, with values matched as `warpspec check --json` writes them and the Informal Trace Format's `#set`, `#tup`, `#map` and `#bigint`. The first line is matched against every state of `Init`, even under a `VIEW`, each later one against the states reached in one step of `Next`, after up to `--hidden N` unobserved steps, or by stuttering unless `--no-stutter`; an `action` keeps only that action's steps. The cfg's invariants and its initial-state and `[][A]_v` properties are checked along every path the log allows, hidden steps included, unless `--no-invariants`. A spec that calls TLC's runtime operators sees the registers `Init` set and the level of each state in the behavior. A log that does not conform gets the first line no state matches, the states matched before it, and the nearest candidate states with the variables they get wrong, in text or `--json`. Exit codes: 0 conforms, 20 initial state mismatch, 21 transition mismatch, 22 invariant or property violated along the log, 1 usage, log, spec or build error. It runs on every CPU backend (`--cpu-backend`). See [docs/conform.md](docs/conform.md)
- Remove the C99 CPU backend (`--cpu-backend c`, `WARPSPEC_CPU_BACKEND=c`, `tla-gpu-gen --emit-c` and the C compiler discovery behind them), now that the Cranelift JIT lowers every construct it did: a CPU check runs on the JIT by default and on the rustc runner when asked or when the JIT cannot run the model. The removed value is a usage error that names `auto`, `jit` and `rustc`. The generator writes the JIT's IR and description with `--emit-lir PATH.lir` (the IR there, the description beside it as `.json`; any other extension is a usage error), and a checkpoint saved under `c` resumes under `jit` or `rustc`. The JIT now compiles a `match` on a 128-bit integer, which it used to refuse, as a chain of compares, checked bit for bit against the LIR interpreter and rustc
- Add `warpspec pcal`, a PlusCal translator in Rust (`warpspec-pcal`, `pcal/`) that needs no Java. It is a port of pcal.trans 1.12 and writes the same text: the translation between `BEGIN TRANSLATION` and `END TRANSLATION` with pcal.trans's checksums, and the same `.cfg`. It reads `--algorithm` and `--fair algorithm` in P-syntax and C-syntax, honors `PlusCal options`, and takes pcal.trans's options as written (`-wf`, `-sf`, `-wfNext`, `-nof`, `-termination`, `-nocfg`, `-noold`, `-label`, `-reportLabels`, `-labelRoot`, `-lineWidth`, `-noDoneDisjunct`, `-version`) or in long form (`--wf`, ...). `--check` exits 1 when the file's translation is out of date, without writing. Errors print as `file:line:col`, and `--json` prints one object with an error's kind and position. All 125 PlusCal modules in the examples corpus and pcal.trans's own tests translate byte for byte as pcal.trans does. `cargo xtask verify pcal-parity` compares the two and can also check both translations with SANY and TLC. See [docs/pcal.md](docs/pcal.md)
- A named INSTANCE of a module that defines a prefix or postfix operator (`-. a == ...`, `a^+ == ...`) is expanded instead of dropped, so `M!Op` and `M!-.(a)` work, and the module's own `-a` and `a^+` call its operators. Before, every `M!Op` of such an instance was an unsupported operator.
- An operator symbol the spec binds is what its applications call, as in TLC: a definition or constant of the module, of a module enclosing it, or of one it extends or instantiates, an operator parameter (`AllZero(-. _)`) or a LET definition. So a module without Naturals can define its own `a + b`, `-a` applies a module's own `-.`, and such an operator whose body is an action (`-. a == a' = 1`, `a ++ b == a' = b`) generates its transitions. Before, `+` and the standard modules' other infix operators always computed the standard operator, `-a` always negated, and an action written with an operator symbol failed to generate.
- `WITH` can substitute an infix, prefix or postfix operator constant (`CONSTANT _ ** _`) by an operator symbol, a LAMBDA or an operator's name, as in `WITH ** <- *` or `-. <- LAMBDA a : 50 - a`; the symbol means the instantiating module's operator, so `WITH ** <- +` passes on a `+` the module defines.
- A named INSTANCE of a standard module, such as `Q == INSTANCE Sequences` or `R == INSTANCE Naturals`, gives `Q!Len(s)`, `R!+(a, b)`, `I!-.(a)` and `T!:>(a, b)`, and an instance of a module that extends one gives its operators too (`M!+`). Each is the standard operator, as in TLC, whatever the spec defines, binds as a parameter or substitutes in the cfg under the same name (`Nat == {0}`, `Check(Len(_))`, `CONSTANT Len <- Over`). These were unsupported operators.
- A `LOCAL` infix or prefix operator, or a `LOCAL` definition named like a standard module's operator (`LOCAL Len(s) == ...`), is renamed apart from the other definitions of its name instead of being refused or read as the standard one. The rename reaches only the module's own uses, so what its instances copy from other modules, such as their `1 + 2` or `Len(s)`, keeps meaning those modules' operators, and an instance that binds the name for itself (`\E Step \in S`) no longer stops it.
- A named INSTANCE whose module extends one with a `LOCAL` definition it defines again (`LOCAL H` in `A`, `H` in `M`, `M` extending `A`) is expanded with each module reading its own `H`, instead of being dropped.
- Check RECURSIVE operators and recursive functions that recurse on a state's values without unrolling them at generation time. A recursion whose body is `IF c THEN base ELSE step`, with the step a tail call or a chain of `\o`, `\cup` or `Append` around one recursive call, now runs as a loop in the generated model, on every backend including the GPUs. `MCbtree` and `TLCSailfish1` from tlaplus/Examples, which used to time out at generation, now generate in under 3 s and match TLC's counts (374,727 and 109,604 distinct states), and `TLCSailfish2`, refused before, generates. Recursion that never ends on a reachable state is an evaluation error at the state where TLC overflows its stack. Operators that call each other, such as `RECURSIVE IsEven(_), IsOdd(_)`, are split into cases over a small runtime argument like other recursion, where they used to nest until the generator gave up, and a recursive predicate on a runtime value in `Next` with no `\/`, quantifier or `=>` is one guard instead of being expanded without end. Recursion the generator still cannot stage is refused with the `file:line:col` of the operator's definition. Generating also no longer formats an error message for every successful record field read, so `CoffeeCan` with 1000 beans generates in 5.9 s instead of 13.8 s
- `warpspec check` shows a long search's progress on stderr: depth, states generated and distinct, states left on the queue and the rate. It starts 2 seconds in, redraws in place each second on a terminal and prints a line every 10 seconds otherwise. CPU breadth-first, depth-first and simulation runs report it, as do CUDA searches and Metal's plain breadth-first search. `--json` and the new `--quiet` (`-q`) turn it off, and `WARPSPEC_PROGRESS_INTERVAL=SECS` sets how often it shows
- `warpspec tlc` prints TLC's progress reports while the search runs, 3 seconds in and then every minute as TLC does: 2200 for breadth-first search, 2206 for `-dfid` and 2209 for `-simulate`, in TLC's `-tool` forms under `-tool`. Under `-tool` the final report is repeated before the 2199, 2204 or 2210 totals, as TLC prints it. A breadth-first search a violation, deadlock or evaluation error stops now closes with TLC's 2190, 2199 and 2194 messages (and 2200 under `-tool`), and a simulation with TLC's 2210 totals, whether or not a behavior failed
- `warpspec check --json` reports carry `schema_version` (1), and [docs/schema/check-v1.json](docs/schema/check-v1.json) is their JSON Schema. It lets objects carry keys it does not list, since a field added within a version is a compatible change. A test validates real reports of every outcome against a closed copy, so a field the report gains needs the schema too
- Add a GitHub Action (`uses: praveenperera/warpspec@v0.3.0`) that installs the release binary on Linux, macOS and Windows runners, checks its SHA-256 and optionally runs warpspec; see [docs/github-action.md](docs/github-action.md)
- CI now builds and tests the CLI on macOS (Apple silicon, with Metal tests when the runner's GPU supports it) and Windows, and tests the GitHub Action on all three

- `warpspec tlc` now runs TLC's `-coverage N`, `-dump FILE`, `-dump dot[,actionlabels][,colorize] FILE`, `-dumpTrace json|tla FILE` and `-difftrace`, which it used to ignore or refuse. `-coverage` prints TLC's coverage block (2201, 2773, 2772, 2202) with each action's source range; TLC's per-subexpression and per-variable lines are not printed. The plain and DOT dumps, the JSON and TLA+ counterexamples and the diffed traces match TLC's byte for byte where TLC prints variables and record fields in declaration order (see [docs/architecture.md](docs/architecture.md#exit-codes-and-tlcs-command-line) for the differences). `-dump dot` with `constrained`, `snapshot`, `stuttering` or `strict` and the other `-dumpTrace` formats are refused by name, `-dump` and `-coverage` with `-simulate`, `-dfid`, `-continue` or `-checkpoint` are a usage error, `-dumpTrace` under `-continue` or `-dfid`, where TLC writes no file, is ignored with a warning, and two dumps into one file, which TLC writes one over the other, are refused. The trace dumps hold a stuttering lasso's closing step, the initial state a PROPERTY fails, an ALIAS's `_format` field and the values each step's action was called with, as TLC's do
- `warpspec check` adds `--dump-states PATH` (TLC's plain `-dump`), `--dump-trace-json PATH` and `--dump-trace-tla PATH` (TLC's `-dumpTrace`) and `--diff-trace` (TLC's `-difftrace`). `--json` reports the files under `dump_states` and `trace_dumps`. The trace dumps do not combine with `--continue` or `--dfid`, `--dump-trace-tla` needs a file name that is a TLA+ module name, and two dumps into one file are a usage error
- An initial state that falsifies a PROPERTY's state predicate is now printed with the error (`Error: Property P is violated by the initial state:`), as TLC prints it, in `warpspec check` and `warpspec tlc`; `warpspec tlc` prints the initial state an invariant fails, too
- A cfg TLC cannot parse now gets TLC's own `-tool` message code: 5003 when a keyword ends the file, 5004 for a section given twice, 5006 for an unexpected token, 5007 for a lexical error and 5002 for the rest, with the cfg lexed as it is parsed, as TLC does, so the first error in the file is the one reported; every malformed cfg used to get 5002. The exit code is still 151
- `warpspec doctor` (and `--json`) checks whether this machine is ready to check specs. It reports the warpspec and `tla-gpu-gen` versions and paths, CPU cores and Cranelift support, the GPU (Metal on macOS; the NVIDIA driver and NVRTC on Linux and Windows), `cargo` and `rustc` if installed, and the cache directory's path, size and writability, with a hint for each problem. It exits 1 only when `tla-gpu-gen` is missing or broken or the cache directory is not writable. A missing GPU or Rust toolchain does not fail it.
- `warpspec cache status|clean|prune` reports and empties the cache. `status` prints the size of each area, the number of entries and the oldest and newest entry times. `clean` deletes everything warpspec wrote except downloaded NVRTC; `--models`, `--target` and `--nvrtc` pick areas, and `--all` includes NVRTC. `prune --max-age DAYS` or `--max-bytes BYTES` deletes the least recently used models until the rest fit, and `--dry-run` only lists them. Each subcommand takes `--cache-dir` and `--json`. Only entries named as warpspec names them are deleted, never lock files or anything else in the directory. Checks now hold a shared lock on `cache.lock` while they run, and `clean` and `prune` refuse to delete anything (exit 1) while any process holds it.
- `tla-gpu-gen --version` prints the generator's version.

## [0.2.1] - 2026-12-03

- The five platform binary npm packages moved to the `@warpspec` scope: `@warpspec/linux-x64-gnu`, `@warpspec/linux-arm64-gnu`, `@warpspec/darwin-arm64`, `@warpspec/darwin-x64` and `@warpspec/win32-x64-msvc`. npm's spam check refused the unscoped Windows package name, so scoped names let Windows npm installs work. `npx warpspec` and `npm install -g warpspec` are unchanged.

## [0.2.0] - 2026-12-03

Most checks no longer need a Rust toolchain. CPU checks compile the model in-process with Cranelift, NVIDIA GPU checks need only the driver, and Apple silicon Macs check on the GPU through Metal. This release also adds TLC's command line (`warpspec tlc`) and exit codes, a pure-Rust front end that matches SANY, and most of TLC's other search modes: simulation, depth-first iterative deepening, `-continue`, checkpoints, state-graph dumps and coverage. New prebuilt binaries cover Intel Macs and Windows x64.

### Breaking changes

- Exit codes now follow TLC wherever TLC defines one. A PROPERTY that fails in an initial state or on a step (`[][A]_v`) exits 13, as TLC files it with liveness; 0.1.0 exited 12. A spec SANY rejects, or a missing spec file, exits 150, and a cfg TLC rejects exits 151; both used to exit 1. The full table is under TLC compatibility below.
- The default CPU backend is now the Cranelift JIT, not a runner compiled with rustc. Pass `--cpu-backend rustc` (or set `WARPSPEC_CPU_BACKEND=rustc`) for the old path.
- NVIDIA GPU checks no longer compile Rust kernels. warpspec writes the kernels as PTX itself and uses NVRTC only when needed (see below).
- Without `--slots`, CPU runs size the fingerprint table themselves. The table starts at 2^20 slots (8 MiB), grows as it fills and spills to disk past a memory budget; 0.1.0 always reserved 2^27 slots (1 GiB). `--slots N` still fixes the size.
- `--int-bits` accepts only 1 to 32, matching TLC's 32-bit integers, and `--slots` accepts at most 2^32.
- Counterexample steps are named by the bare operator, as TLC prints them (`RMPrepare`, not `RMPrepare(r1)`). `--json` keeps the full call in each step's new `call` field.
- Inputs TLC rejects are now rejected too: cfg substitutions of a variable or of an undefined name, substitution chains and cycles, and INSTANCEs that leave a constant or variable unsubstituted or substitute one twice.
- Model libraries loaded with the runner's `gen-cpu-bfs --lib PATH` (not `warpspec check --lib DIR`, which adds a module search directory) use model ABI version 6. Versions 1 to 5 still load, but `--dump-dot` and `--coverage` need version 3 or later.
- `--json` reports no longer carry `unchecked_assumptions`. An ASSUME the generator cannot evaluate now stops the check (exit 1) instead of passing with a warning.

### Zero-toolchain execution and backends

- `warpspec check` compiles a CPU check's model in-process with Cranelift, with no cargo, rustc or C compiler involved. A small spec's first check into an empty cache takes about 0.1 s (it took about 7 s with rustc), and a warm check of a small spec starts in about 10 ms. Search speed is within about 10% of a rustc build.
- The JIT runs every CPU search mode and counterexample traces. It also runs the liveness pass (`PROPERTY`, `WF`, `SF`, `~>`, initial-state and `[][A]_v` conjuncts), including under SYMMETRY, with the same verdicts, counts and lasso counterexamples as the rustc runner.
- `--cpu-backend auto|jit|c|rustc` (or `WARPSPEC_CPU_BACKEND`) picks the compiler. `auto`, the default, tries the JIT first. A model the JIT cannot compile goes to a C compiler if one is on the machine (optional; `WARPSPEC_CC`, then `clang`, `gcc`, `cc` or `zig cc`), and otherwise to the rustc runner, with a note saying why. An explicit `jit` or `c` stops with the reason instead.
- A few models still need the rustc runner. These are models with a VIEW, a state wider than 64 words, or liveness atoms the lowering cannot translate. With no cargo on `PATH`, such a check stops and explains why it needs Rust.
- A checkpoint saved under one CPU backend resumes under any other.
- When a check cannot use the GPU, stderr lists every reason with how to fix it, naming the variable, PROPERTY or flag and its location, and `--json` reports them in `gpu_ineligible`.
- If the spec, cfg, modules and flags are unchanged, a cached check skips the generator (`generate cached` in the summary, `cache.inputs_hit` in `--json`).
- Killing `warpspec` now kills the runner, compiler and generator it started. On Linux this holds under `kill -9` too.

### NVIDIA direct PTX and Apple silicon Metal

- **NVIDIA:** warpspec writes the model's CUDA kernels as PTX in pure Rust, and the NVIDIA driver compiles them, so a GPU check needs only the driver. This covers `sm_70` and newer, including states wider than 64 bits and Windows. Against NVRTC-compiled kernels, the search ran 1.6 to 1.8 times faster on PaxosCommit and LamportMutex, and within 6% on EWD998. The LamportMutex and EWD998 runs predate the GPU's refusal of CONSTRAINT checks on pruned states, so `--gpu` now refuses those configs and the default backend checks them on the CPU. `--compact` and `--spill` run on the GPU, and the PTX is cached per model.
- NVRTC is needed only for `--simulate`, GPUs older than `sm_70`, and models the PTX emitter refuses. If no toolkit, Python wheel or cached copy is found, `warpspec install-nvrtc`, `--install-nvrtc`, `WARPSPEC_INSTALL_NVRTC=1` or a yes at an interactive prompt downloads NVIDIA's redistributable NVRTC (13.5.37 or 12.9.86, whichever compiles for the GPU), checked against pinned SHA-256s. warpspec itself ships nothing of NVIDIA's. `WARPSPEC_CUDA_BACKEND=ptx` or `nvrtc` forces one compiler. See [Direct PTX](https://github.com/praveenperera/warpspec/blob/v0.2.0/docs/architecture.md#direct-ptx) and [Finding and installing NVRTC](https://github.com/praveenperera/warpspec/blob/v0.2.0/docs/architecture.md#finding-and-installing-nvrtc).
- **Apple silicon:** on macOS 15 or later, `--gpu` and the default backend lower the model to Metal and search it in-process, with no Rust toolchain or Xcode. Metal checks safety and liveness (`PROPERTY`, `WF`/`SF`) and prints invariant, deadlock and lasso counterexamples from the GPU. It also runs `--compact`, `--spill` and `--simulate`, and the fingerprint table grows in place. See [Metal](https://github.com/praveenperera/warpspec/blob/v0.2.0/docs/architecture.md#metal) and [Metal liveness](https://github.com/praveenperera/warpspec/blob/v0.2.0/docs/architecture.md#metal-liveness).
- `--frontier N` sizes the GPU frontier buffers. A full buffer stops with a hint to raise it.
- The default backend falls back to the CPU, and `--gpu` refuses, for anything the GPU does not run. That includes liveness PROPERTIES on NVIDIA, a VIEW, CONSTRAINT checks on pruned states, TLC's runtime operators, `--no-deadlock`, `--continue`, `--dfid`, `--checkpoint`, `--dump-dot` and `--coverage`. On NVIDIA, counterexample traces are rebuilt on the CPU. See [When a check cannot use the GPU](https://github.com/praveenperera/warpspec/blob/v0.2.0/docs/architecture.md#when-a-check-cannot-use-the-gpu).

### TLC compatibility and `warpspec tlc`

- `warpspec tlc [-option] Spec[.tla]` takes TLC's command line, so scripts written for `java tlc2.TLC` can run warpspec instead. It reads TLC's search, checkpoint and output options and prints TLC's messages in TLC's order, framed with TLC's message codes under `-tool`. Options that only tune TLC are accepted with a warning, and options whose output warpspec cannot produce are refused by name.
- `warpspec check` and `warpspec tlc` exit with TLC's codes:

  | Outcome | Exit |
  |---|---:|
  | No error | 0 |
  | Paused by Ctrl-C or SIGTERM under `--checkpoint` | 3 |
  | An ASSUME that is false, not a Boolean, or raises an error | 10 |
  | Deadlock | 11 |
  | An invariant, or a `[]P` PROPERTY, violated | 12 |
  | A temporal PROPERTY, or one that fails in an initial state or on a step (`[][A]_v`), violated | 13 |
  | An error evaluating an action or computing a successor | 75 |
  | An error evaluating an invariant | 76 |
  | A spec SANY rejects, or a missing spec file | 150 |
  | A cfg TLC rejects | 151 |
  | Anything else that stops the check (usage, unsupported construct, capacity) | 1 |

  Four differences from TLC remain. A failed `Assert` in an action exits 75 where TLC exits 14. An error evaluating Init exits 1 where TLC exits 75. An error evaluating a `[][A]_v` property exits 76 where TLC exits 14. `--continue` exits with its highest-ranked failure's code where TLC exits 0. See [Exit codes and TLC's command line](https://github.com/praveenperera/warpspec/blob/v0.2.0/docs/architecture.md#exit-codes-and-tlcs-command-line).
- TLC's `TLCGet("level")`, `TLCGet(i)`, `TLCSet(i, v)`, `Print` and `PrintT` run during the CPU search, where TLC runs them. Printed lines appear before the result and in `--json`'s `prints`. A model that calls `TLCSet` searches on one worker. Combinations whose effects TLC orders around a CONSTRAINT or ACTION_CONSTRAINT in a way warpspec cannot match are refused, naming the operator. See [Runtime builtins](https://github.com/praveenperera/warpspec/blob/v0.2.0/docs/architecture.md#runtime-builtins).
- The Java-implemented operators of TLC and the CommunityModules are evaluated in ASSUMEs and constant definitions instead of being refused. This covers `ToString`, `SortSeq`, `IOEnv`, the JSON and CSV operators and a seeded `RandomElement`, among others. A call that depends on the state is refused, with its location.
- Counterexamples print through the cfg's `ALIAS`, as in TLC, in text and `--json`. See [ALIAS](https://github.com/praveenperera/warpspec/blob/v0.2.0/docs/architecture.md#alias).
- False ASSUMEs are reported in TLC's words. ASSUMEs that fail an `Assert`, raise an error or are not Boolean exit 10 instead of being left unchecked.
- Values are ordered as TLC orders them, so `CHOOSE` and iteration order match TLC. Evaluation errors such as a `CHOOSE` with no match, comparisons across incompatible kinds, an error computing a quantifier's domain, and errors inside `ENABLED` are raised where TLC raises them.

### Language coverage and builtins

- `warpspec-syntax` is a pure-Rust TLA+ parser and semantic checker ported from SANY. It accepts and rejects what SANY does, including user-defined operators, indentation-sensitive `/\` and `\/` lists, proofs, unicode and modules declared after the root in the same file. Its verdicts agree with SANY on 873 modules. The generator now uses it, so a spec SANY rejects is reported with SANY's message and location, and the TLAPS proof modules are built in. See [docs/syntax.md](https://github.com/praveenperera/warpspec/blob/v0.2.0/docs/syntax.md).
- The cfg reader matches TLC's and goes further. It reads operator tables (`F(1, 2) = 7`), negative integers, tuples and module-scoped values (`X = [M]v`). POSTCONDITION is refused.
- `VIEW` is supported for safety checking, with fingerprints taken over the view as in TLC.
- SYMMETRY covers sequences of records, nested values and variant records. Canonicalization is much faster, for example 12x on `SimplifiedFastPaxos/Paxos.cfg` and 61x on `FastPaxos.cfg`. Temporal PROPERTIES under SYMMETRY are checked over every state, which avoids verdicts TLC can get wrong over orbits; `--skip-liveness` keeps the reduction for safety.
- Wider instance support, including parameterized instances of modules with variables and `LAMBDA` substitutions.
- New data support:
  - Sparse sets over universes larger than 4,096 values, sized by a `Cardinality(v) <= k` bound.
  - Set filters, maps and `UNION` over runtime sets.
  - Functions whose domain changes at run time, such as bags and zero-based sequences.
  - Records whose fields differ by kind.
  - Sequences up to 128 bits wide.
  - Constant sets larger than 4,096 values.
  - `SelectSeq` with a test that reads state.
  - `RECURSIVE` operators evaluated up to 4,096 calls deep.
- `[][]P` is checked as `[]P`.
- Of the 191 exhaustive tlaplus/Examples models, 153 now generate. 149 of those match TLC's counts or violation (136 exact counts and 13 violations), and none differs; the other 4 have no comparable TLC result. See [docs/benchmarks.md](https://github.com/praveenperera/warpspec/blob/v0.2.0/docs/benchmarks.md#tlaplusexamples-coverage).

### Search modes, spilling and checkpointing

- `--simulate` walks random behaviors, as TLC's `-simulate` does, with `--num-traces` (default 10,000), `--depth` (default 100) and `--seed`. A seed gives the same behaviors on the CPU, Metal and NVIDIA. See [Simulation](https://github.com/praveenperera/warpspec/blob/v0.2.0/docs/architecture.md#simulation).
- `--dfid MAX_DEPTH` searches by depth-first iterative deepening, as TLC's `-dfid` does, with matching distinct counts at every depth. See [Depth-first iterative deepening](https://github.com/praveenperera/warpspec/blob/v0.2.0/docs/architecture.md#depth-first-iterative-deepening).
- `--continue` keeps searching past invariant violations, deadlocks and overflows. It then reports each failure with its count and a shortest trace, and `--json` lists them under `violations`. See [Continuing past violations](https://github.com/praveenperera/warpspec/blob/v0.2.0/docs/architecture.md#continuing-past-violations).
- `--checkpoint DIR` saves the CPU search at level boundaries, every `--checkpoint-interval` seconds (300 by default), and on Ctrl-C or SIGTERM, which exits 3. `--recover DIR` resumes it to the exact counts and verdict of an uninterrupted run. See [Pausing and resuming](https://github.com/praveenperera/warpspec/blob/v0.2.0/docs/architecture.md#pausing-and-resuming).
- `--compact BUCKETS --spill DIR` moves the visited set and frontier into host memory and then files once they outgrow the compact table or GPU memory, with exact counts, on the CPU, Metal and NVIDIA. `--spill-ram` bounds host memory; it defaults to half of available memory, within a container's cgroup limit on Linux. See [Spilling to host memory and disk](https://github.com/praveenperera/warpspec/blob/v0.2.0/docs/architecture.md#spilling-to-host-memory-and-disk).
- `--dump-dot PATH` writes the state graph as Graphviz DOT in the form TLC's `-dump dot,actionlabels` writes. `--coverage` prints TLC-style per-action `distinct:generated` counts. See [State graph and coverage](https://github.com/praveenperera/warpspec/blob/v0.2.0/docs/architecture.md#state-graph-and-coverage).
- `--no-deadlock` turns deadlock checking off at run time and reuses the cached model.
- Counterexamples now cover more cases:
  - A liveness violation prints its lasso states as TLC does (`lasso_trace` in `--json`), using the shortest stem and cycle.
  - A violated `[][A]_v` PROPERTY prints a shortest behavior through the failing step.
  - Errors evaluating an invariant (76) or computing a successor (75) print the trace that leads to them.
- `--json` adds `mode`, `cpu_backend`, `prints`, `alias`, `simulation`, `coverage` and `stats.dfid`.

### Correctness and verification

- Fixed:
  - `\div` by a negative divisor now floors, as TLC does.
  - A negative constant before an operation such as `(-1) + (IF ...)` is no longer evaluated as the negation of the whole sum.
  - A state past an invariant's integer bound now reports the invariant violated (12), not an encoding overflow (75).
  - CONSTRAINT and ACTION_CONSTRAINT now behave as in TLC: invariants and properties are also checked on the states and steps they prune, and several constraints are evaluated in cfg order.
  - `[x \in S |-> e][k]` evaluates `e` at `k` alone, so an error at another key no longer stops the run.
- Every counterexample can be checked against TLC with `cargo xtask verify validate-traces`, which replays each trace step by step with TLC as an independent oracle.
- Differential fuzzing against TLC runs nightly (`cargo xtask fuzz diff`), and `cargo xtask fuzz` plugs warpspec into [FuzzTLA](https://github.com/tlaplus/model-checker-hardening). See [docs/fuzzing.md](https://github.com/praveenperera/warpspec/blob/v0.2.0/docs/fuzzing.md).
- A cross-backend differential test holds the Cranelift, C, Metal and CUDA lowerings to rustc's results bit for bit, under UBSan and ASan.
- Chaos, metamorphic, stress and sanitizer suites cover table sizing, spilling and thread counts, and CI runs on every pull request.

### Packaging and platforms

- Prebuilt binaries ship for Linux x64 and arm64 (glibc 2.28 or newer), macOS on Apple silicon and Intel (new), and Windows x64 (new).
- Install with `install.sh` on Linux and macOS:

  ```sh
  curl -LSfs https://github.com/praveenperera/warpspec/releases/latest/download/install.sh | sh
  ```

  On Windows, use `install.ps1` in PowerShell:

  ```powershell
  & ([scriptblock]::Create((irm https://github.com/praveenperera/warpspec/releases/latest/download/install.ps1)))
  ```

  You can also use `npx warpspec` or `npm install -g warpspec` (new `warpspec-darwin-x64` and `warpspec-win32-x64-msvc` packages).
- On Windows the cache defaults to `%LOCALAPPDATA%\warpspec`, and bundled modules checked out with CRLF line endings are still recognized.

## [0.1.0] - 2026-12-01

- Add the `warpspec` command: `warpspec check Spec.tla [Spec.cfg]` generates the model, compiles it into a cached runner (`~/.cache/warpspec`) and checks it on an NVIDIA GPU or every CPU core, printing a TLC-style summary (and shortest counterexample trace on safety/deadlock violations) or, with `--json`, one JSON object. Its exit codes are TLC's: 0 for no error, 12 for a violated invariant or safety/action property, 13 for a violated liveness property, 11 for deadlock, 10 for a false assumption, 76 for an error evaluating an invariant and 75 for one computing a successor, and 1 when the check couldn't run. `warpspec gen` writes only the generated Rust.
- Add shortest counterexample traces with decoded TLA+ states for invariant and deadlock violations (`--no-trace`, `--trace-limit N`), in both TLC text output and `--json`
- Add CPU liveness, `WF`/`SF` fairness, and initial/action `PROPERTY` checking via generalized Büchi automata over the explored state graph (pass `--skip-liveness` for safety only)
- Bundle `CommunityModules`, `TLCExt` and `Randomization` into `tla-gpu-gen`, removing the need for `--lib` on specs that extend them
- Each GitHub release ships `warpspec` and `tla-gpu-gen` for Linux x86_64 and arm64 (glibc 2.28 or newer) and Apple silicon, with SHA-256 checksums, an `install.sh` that installs them into `~/.local/bin` (`curl -LSfs https://github.com/praveenperera/warpspec/releases/latest/download/install.sh | sh`), and `cargo binstall` metadata
- Publish `warpspec` to npm: `npx warpspec check Spec.tla` or `npm install -g warpspec`. The `warpspec` package runs the binaries from `warpspec-linux-x64-gnu`, `warpspec-linux-arm64-gnu` or `warpspec-darwin-arm64`, which each hold the release's `warpspec` and `tla-gpu-gen`, and needs no install script
- Add the `skills/warpspec` agent skill for modelling a design in TLA+ and reading `warpspec check --json`
- Replace the 26 Python and shell maintenance scripts in `scripts/` with `cargo xtask` (including sharded parallel PTX compilation for GPU corpus verification)

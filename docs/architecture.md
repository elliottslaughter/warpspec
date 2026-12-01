# Architecture

tla-gpu-model-checker compiles a TLA+ spec and its TLC config into a `no_std` Rust model, then runs breadth-first search over that model on the CPU or, through [cuda-oxide](https://github.com/NVIDIA/cuda-rust), on an NVIDIA GPU. Both drivers run the same generated code.

## Checking your own spec

`warpspec check Spec.tla [Spec.cfg]` (the `cli/` crate) does the whole pipeline. It runs `tla-gpu-gen` into scratch space and keys a cache entry on the SHA-256 of the generated Rust, the backend and the embedded driver sources. Unless the cache holds that entry already, it compiles a runner: `host/` built with its `sweep` feature, whose model list (`TLA_SWEEP_MODELS`) names only this model. The runner runs `gen-cpu-bfs` or `gen-gpu-bfs`, and the CLI reads the runner's JSON or `checker error:` line into a verdict and a TLC exit code. The CLI embeds `host/`, `model/*.rs`, `kernels/` and `gen/modules/` at build time (`cli/build.rs`) and writes them under the cache, so an installed binary needs no checkout. Generation takes milliseconds and always reruns, so a changed module the spec extends can never reuse a stale runner.

The cache (`~/.cache/warpspec`, or `--cache-dir`, `WARPSPEC_CACHE_DIR` or `$XDG_CACHE_HOME/warpspec`) holds:

| Path | Contents |
|---|---|
| `runtime/<hash>/` | The embedded driver sources, one tree per CLI build |
| `models/<key>/` | `model.rs`, its `models.rs` list and the compiled `runner`; GPU entries also hold `gpu-src/` with the model's PTX |
| `target/` | The cargo target directory every runner shares, so a new model recompiles only the host crate |
| `target-oxide/<arch>/` | cuda-oxide's target directory for kernel builds |
| `build.lock` | Serializes runner builds, which share `target/release/tla-gpu-host` |

For `--gpu`, the CLI replaces the `gen_kernels!` list at the end of `kernels/src/lib.rs` with the one model and builds the PTX with `cargo +1.99.1 oxide build --arch <sm_XX>`, as `scripts/build-ptx.sh` does. It writes the PTX where `host/` embeds it and builds the host with `gpu,sweep`. The arch comes from `nvidia-smi`, or from `WARPSPEC_ARCH` when building ahead with `--build-only`.

To add a model to the committed regression set instead, generate it into `model/gen/` and list it in `host/src/generated.rs` (`models!`) and `kernels/src/lib.rs` (`gen_kernels!`):

```bash
cargo run --release -p tla-gpu-gen -- Spec.tla Spec.cfg model/gen/my_spec.rs
cargo run --release --manifest-path host/Cargo.toml -- gen-cpu-bfs --model my_spec --threads 8
```

A spec that EXTENDS CommunityModules needs `--lib <CommunityModules>/modules`, and one with liveness properties needs `--skip-liveness`.

## Front end

`gen/` (`tla-gpu-gen SPEC CFG OUT.rs`) parses the spec with [tla-mc](https://crates.io/crates/tla-mc)'s parser. There is no SANY front end. The generator reads INIT and NEXT (or a SPECIFICATION of the form `Init /\ [][Next]_vars`), CONSTANTS, INVARIANTS, `[]P` PROPERTIES, CONSTRAINT, ACTION_CONSTRAINT and SYMMETRY. Liveness properties and fairness are refused unless `--skip-liveness` is given, in which case they are not checked. VIEW is refused, because TLC keeps the first state to reach each view, so its generated count depends on its exploration order.

TLC checks the ASSUMEs of the root module and of the modules it extends before it computes a state, and skips those of instantiated modules. The generator evaluates them at generation time and refuses one that is FALSE. An ASSUME it cannot evaluate, such as `N \in Nat` or one calling `Assert`, is left unchecked and named in the model's notes; `warpspec check` reports these as `unchecked_assumptions` and warns after a pass. A cfg with neither SPECIFICATION nor INIT and NEXT, for a spec with no variables, only checks the ASSUMEs. There every ASSUME must evaluate to TRUE, every constant must have a value, every cfg substitution must name a definition and every INSTANCE must load, as TLC requires. The model then has no states.

A parameterized instance `P(x) == INSTANCE M`, defined at module level, is supported when `M` declares no variables and each parameter is a constant of `M` that `WITH` does not substitute and `M` never binds. Each definition `Op` of `M` becomes `P/n!Op` for `n` parameters, with the parameters first. So `P(a)!Op(b)` reads `P/1!Op(a, b)`, and a use with the wrong number of arguments names nothing. `P(a)!Thm` names the statement of a theorem `Thm` of `M`. Nested uses such as `P(a)!Op(P(b)!Op2)` are refused.

An INSTANCE is not expanded, so its definitions are unknown, when tla-mc's expansion would read differently from TLA+: `M`'s modules define a name twice (a LOCAL definition), a definition is named like tla-mc's `__sub_` helpers, `WITH` substitutes an operator constant that `M` applies, a named instance's `M` defines an infix or prefix operator, or a constant of `M` has no substitution and nothing of that name is defined where it is instantiated.

## State layout

Each variable's type comes from a TypeOK-style `v \in S` invariant conjunct. Failing that, the generator uses the variable's Init values, widened by the values Next assigns until they stop growing. Integer ranges are tightened from CONSTRAINT and invariant bounds. An integer with no bound gets `--int-bits` bits (5 by default) and a runtime overflow check.

Bounded integers, enums, Booleans, bitsets over finite universes and bounded sequences are packed first-fit decreasing into a few `u64` words (`gen/src/ty.rs`). PaxosCommit's `msgs \in SUBSET Message`, for example, becomes a 215-bit set over the 215 messages its constants allow. A set of sequences, `v \in SUBSET Seq(S)`, takes its universe from invariant conjuncts that bound its members' lengths, such as `\A s \in v : Len(s) < N`; a member outside those lengths cannot be encoded and stops the run.

## Staged evaluation

Constants and constant-level definitions are folded at generation time (`gen/src/stage.rs`). What remains of each action becomes branch-light Rust over the state words. Runtime values the generator can't fold are tracked with what they may hold:

- integers carry an interval through arithmetic, IF arms, `Len` and `Cardinality`, so comparisons the interval decides fold away
- sets whose members are known only at run time become bitsets over a universe built from every value the operands may take
- Cartesian products, function sets, record sets and `SUBSET` of a runtime set stay as descriptions, enumerated only when a membership test or a quantifier needs them (at most 2^16 members)
- a function `[j \in 1..n |-> e]` with `n` a runtime integer becomes a packed sequence of `max(n, 0)` elements, each evaluated with its checks guarded by `j <= n`; it is stored, compared or selected against sequences of another element type element by element
- a RECURSIVE operator or recursive function whose argument is small and runtime-valued is split into at most 256 constant cases, each unrolled at generation time
- a LET definition, operator argument, zero-arity definition or call with constant arguments is staged once per branch and reused at every later reference (call by need), together with the checks its staging raised
- a quantifier, set filter or set map over a runtime bitset whose body is constant for each element becomes one mask operation per bitset word, not a chain over the elements, and a primeless `\E` counts its witnesses with one popcount per word

Constant arithmetic is checked, so overflow or division by zero fails generation.

## One emit site

`Next` is unrolled into slots following TLC's forking rules: `\/`, `\E`, `x' \in S`, IF and CASE fork. A fork whose subformula has no primes gives the same successor on every branch, so it becomes a guard plus a multiplicity, and the generated count still matches TLC's. Each state computes an enabled-action bitmask. A loop then runs one builder per set bit and sends every successor through a single fingerprint, insert and append site.

An action-level `\E` over a large runtime domain does not unroll. When the domain is `SUBSET S` of a runtime set with more than 4 candidates (out of a universe of at most 63 elements), a runtime range `a..b`, or a product of runtime ranges, spanning more than 8 values in all, the branch becomes one family slot with a loop level per domain (at most 4 nested). The builder of a family slot reads the value of each level from a cursor, builds that successor and steps the cursor like an odometer; subsets are walked in increasing order from the empty set, as TLC enumerates them. The emit loop calls the builder again until the cursor is done, so there is still one emit site. Guards that read a level's value move from the enabled mask into the builder. A body the loop cannot stage, or one whose fork count would depend on a LET function or recursive operator applied to a level's value, unrolls as before, and an `\E` inside ENABLED or inside a primeless subformula (which is counted, not forked) never loops. In bcastByzNoBcast, `\E newMessages \in SUBSET (sent \cup ByzMsgs)` over 10 candidate messages becomes a loop in each of 40 slots instead of 1,024 slots each.

The obvious design, with an emit at every action, was instruction-cache bound on the GPU and 7× slower on LamportMutex. `--inline` runs that design for comparison.

## Errors and refusals

The generator is designed to stop with an error naming any construct it cannot lower rather than emitting an approximate model; the TLC sweep checks that goal on the corpus. At run time:

- a value outside its encoding, a full fingerprint table or a full frontier stops the run
- an `Assert` that fails, or a function applied outside its domain, stops the run
- ACTION_CONSTRAINT prunes a transition after it is generated, as TLC does

Invariants are checked in cfg order, `[]P` properties after them. `invariants_hold` returns 0 or the index of the first that fails into the model's `INVARIANT_NAMES`, so a violation reports `invariant violated: <name>`; a `[]P` property reports the PROPERTY's name. When states at the same depth fail different invariants, the CPU and GPU drivers report the one earliest in the cfg, which can differ from the one TLC reaches first. A failed `Assert`, out-of-domain function or sequence read, 32-bit integer overflow, division or modulo by zero or a negative, or CASE with no true arm and no OTHER inside an invariant reports `error evaluating invariant <name>`. Such checks are guarded as TLC's evaluation order guards them: by the operands of `/\`, `\/` and `=>` evaluated first, by the conditions of the IF and CASE arms they sit in, and in a quantifier, CHOOSE, set filter or set map by membership and short-circuiting. Inside an action, errors raised before later guards are checked in probe slots under only the guards that preceded them, and are reported as `encoding overflow`. No counterexample trace is printed.

## Visited set

There are two exact 64-bit fingerprint sets, shared by the CPU and GPU drivers:

- an open-addressed table of 8-byte slots
- a compact table of 64-byte buckets (`model/cset.rs`, `--compact <buckets>`), which stores each fingerprint as a remainder plus 4 placement bits, 40 bits an entry at 2^28 buckets or more. At 0.9 load that is 5.93 bytes a state, 12.6 GB for 2.13 billion states

Each BFS level is expanded, filtered against the set and then inserted, so inserts take no locks. A full table stops the run rather than dropping states.

States packed into fewer than 64 bits are mixed with a bijective 64-bit `fmix` seeded with bit 63 set (collision-free and never zero). Full 64-bit and multi-word states use a 64-bit fingerprint (mapping zero to one), so a hash collision could hide a state. The collision odds are not reported.

## SYMMETRY

The cfg's permutations are closed into a group, as TLC does, and `fingerprint` hashes the least image of each state under the group. Distinct counts are TLC's orbit counts.

## Building for the GPU

The PTX is committed as `kernels/ptx/tla_gpu.sm_120.ptx` (sm_120, the RTX 50 series), so the GPU host builds with stable Rust and runs on an RTX 50-series GPU with a driver for CUDA 12.8 or newer (older GPUs cannot load sm_120 PTX and need the PTX rebuilt):

```bash
cargo run --release --manifest-path host/Cargo.toml --features gpu -- gen-gpu-bfs --model lm_c6
```

Rebuilding the PTX needs cuda-oxide at the pinned `NVIDIA/cuda-rust` revision, Rust 1.99.1, LLVM tools for that toolchain and a CUDA toolkit:

```bash
scripts/install-oxide.sh
scripts/build-ptx.sh sm_120   # or sm_89 for an L40S; older-arch PTX JITs forward onto newer GPUs
```

The build refuses PTX that contains a `call`, and writes `ptxas -v` register and spill counts next to the PTX. The host embeds `tla_gpu.sm_120.ptx`, so to run PTX built for another arch, copy it over that file before building the host (`scripts/gpu_verify.py` does this when `GPU_VERIFY_ARCH` is set).

## Repository layout

| Path | Contents |
|---|---|
| `gen/` | The generator `tla-gpu-gen`: spec and cfg to a `no_std` Rust model |
| `model/gen/` | Generated models; `scripts/gen_models.sh` rewrites them |
| `model/ewd998.rs`, `model/lamport.rs` | Hand-written models the generator was measured against |
| `model/cset.rs` | The compact visited set |
| `cli/` | `warpspec`, the one-command CLI: generate, compile into a cached runner, run and report |
| `host/` | The CPU and GPU (`--features gpu`) BFS drivers; prints one JSON object per run |
| `kernels/` | The cuda-oxide kernel crate and the committed PTX |
| `specs/` | Specs and configs from tlaplus/Examples, local configs, and generator regression fixtures (`specs/regress/`) |
| `npm/` | The `warpspec` npm package, its three platform packages and `npm/scripts/npm.mjs`, which versions, stages, smoke-tests and publishes them |
| `skills/warpspec/` | Agent skill for modelling and checking with `warpspec check --json` |
| `scripts/` | `install.sh`, and benchmark, TLC oracle, corpus sweep and GPU verification scripts |
| `results/` | Raw JSON, TLC logs, sweep tables and profiles behind the published numbers |

The TLC and tla-mc oracle scripts expect `tla2tools.jar` v1.8.0, CommunityModules and tla-mc in the gitignored `tools/` and `third_party/`, and the tlaplus/Examples checkout in `corpus/examples`.

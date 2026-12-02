# Architecture

warpspec compiles a TLA+ spec and its TLC config into a `no_std` Rust model, then runs breadth-first search over that model on the CPU or, through [cuda-oxide](https://github.com/NVIDIA/cuda-rust), on an NVIDIA GPU. Both drivers run the same generated code.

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

For `--gpu`, the CLI replaces the `gen_kernels!` list at the end of `kernels/src/lib.rs` with the one model and builds the PTX with `cargo +1.99.1 oxide build --arch <sm_XX>`, as `cargo xtask build ptx` does. It writes the PTX where `host/` embeds it and builds the host with `gpu,sweep`. The arch comes from `nvidia-smi`, or from `WARPSPEC_ARCH` when building ahead with `--build-only`.

To add a model to the committed regression set instead, generate it into `model/gen/` and list it in `host/src/generated.rs` (`models!`) and `kernels/src/lib.rs` (`gen_kernels!`):

```bash
cargo run --release -p tla-gpu-gen -- Spec.tla Spec.cfg model/gen/my_spec.rs
cargo run --release --manifest-path host/Cargo.toml -- gen-cpu-bfs --model my_spec --threads 8
```

CommunityModules and TLC's `TLCExt`, `Randomization` and `Bags` are built into the generator, so a spec that extends them needs no `--lib`. A `--lib DIR` module, or one in the spec's own directory, replaces the built-in module of the same name. Liveness properties are checked by `gen-cpu-bfs`, and by `gen-gpu-bfs` only with the opt-in `--liveness-engine coloring` (see [Liveness](#liveness)), which has not yet run on a GPU; to run such a spec on the GPU otherwise, or with `--compact`, generate and run it with `--skip-liveness`, which checks safety only.

## Front end

`gen/` (`tla-gpu-gen SPEC CFG OUT.rs`) parses the spec with [tla-mc](https://crates.io/crates/tla-mc)'s parser. There is no SANY front end. The generator reads INIT and NEXT (or a SPECIFICATION of the form `Init /\ [][Next]_vars`, with any fairness conjuncts, possibly through definitions such as `LiveSpec == Spec /\ Fairness`), CONSTANTS, INVARIANTS, PROPERTIES, CONSTRAINT, ACTION_CONSTRAINT and SYMMETRY. PROPERTIES beyond `[]P` and the SPECIFICATION's fairness go to the liveness pass (below); `--skip-liveness` leaves them unchecked and names them in the model's notes. VIEW is refused, because TLC keeps the first state to reach each view, so its generated count depends on its exploration order.

TLC checks the ASSUMEs of the root module and of the modules it extends before it computes a state, and skips those of instantiated modules. The generator evaluates them at generation time and refuses one that is FALSE. An ASSUME it cannot evaluate, such as `N \in Nat` or one calling `Assert`, is left unchecked and named in the model's notes (unless it calls an operator refused below, which refuses the model); `warpspec check` reports these as `unchecked_assumptions` and warns after a pass. A cfg with neither SPECIFICATION nor INIT and NEXT, for a spec with no variables, only checks the ASSUMEs. There every ASSUME must evaluate to TRUE, every constant must have a value, every cfg substitution must name a definition and every INSTANCE must load, as TLC requires. The model then has no states.

A parameterized instance `P(x) == INSTANCE M`, defined at module level, is supported when `M` declares no variables and each parameter is a constant of `M` that `WITH` does not substitute and `M` never binds. Each definition `Op` of `M` becomes `P/n!Op` for `n` parameters, with the parameters first. So `P(a)!Op(b)` reads `P/1!Op(a, b)`, and a use with the wrong number of arguments names nothing. `P(a)!Thm` names the statement of a theorem `Thm` of `M`. Nested uses such as `P(a)!Op(P(b)!Op2)` are refused.

TLC replaces some operators of these modules with Java. Where the Java computes what the definition means, the generator stages the definition or, for `AreConnectedIn` (Graphs), `shiftR` and `Not` (Bitwise, on 32-bit ints, so they differ from the definitions for a negative argument), `LongestCommonPrefix` (SequencesExt) and `Reduce` (DyadicRationals), computes it the way the Java does. Bitwise's `^^`, `&` and `|` call the overridden helpers `Xor`, `And` and `Or`, so they are computed natively only when the Bitwise module is the built-in text. Native computation applies only when the module's operator is in scope unqualified and not replaced by a cfg substitution; through a named instance such as `D == INSTANCE DyadicRationals`, the generator stages the TLA+ definition and may refuse it. Where the Java does something the definition only stands in for, such as I/O (IOUtils, CSV, Json, CBOR), randomness (Randomization), the current trace or TLC's registers (TLCExt's `Trace`, `CounterExample`, `TLCGetOrDefault` and the like), a value cached from an earlier evaluation (TLCExt's `TLCCache`), or an order of its own (SequencesExt's `SetToSeq`, VectorClocks' `CausalOrder`), a model that evaluates the operator is refused; one that only extends the module still generates. This applies to a module of that name wherever its source comes from, as TLC binds an override by module and operator name. The list is `REFUSED` in `gen/src/bundled.rs`.

An INSTANCE is not expanded, so its definitions are unknown, when tla-mc's expansion would read differently from TLA+: `M`'s modules define a name twice (a LOCAL definition), a definition is named like tla-mc's `__sub_` helpers, `WITH` substitutes an operator constant that `M` applies by anything other than the operator of the same name, a named instance's `M` defines an infix or prefix operator, or a constant of `M` has no substitution and nothing of that name is defined where it is instantiated. A `WITH x <- x` is refused when a module loaded after the instantiating one also declares `x`, as that can only hide a `LOCAL` `x` the substitution means.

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
- CONSTRAINT prunes a successor state before invariant checking (unlike TLC, which checks invariants on a successor before pruning it from the queue)

Invariants are checked in cfg order, `[]P` properties after them. `invariants_hold` returns 0 or the index of the first that fails into the model's `INVARIANT_NAMES`, so a violation reports `invariant violated: <name>`; a `[]P` property reports the PROPERTY's name. When states at the same depth fail different invariants, the CPU and GPU drivers report the one earliest in the cfg, which can differ from the one TLC reaches first. A failed `Assert`, out-of-domain function or sequence read, 32-bit integer overflow, division or modulo by zero or a negative, or CASE with no true arm and no OTHER inside an invariant reports `error evaluating invariant <name>`. Such checks are guarded as TLC's evaluation order guards them: by the operands of `/\`, `\/` and `=>` evaluated first, by the conditions of the IF and CASE arms they sit in, and in a quantifier, CHOOSE, set filter or set map by membership and short-circuiting. Inside an action, errors raised before later guards are checked in probe slots under only the guards that preceded them, and are reported as `encoding overflow`. A failed invariant or a deadlock prints a counterexample trace (below); an `encoding overflow` does not.

## Counterexample traces

When `gen-cpu-bfs` or `gen-gpu-bfs` stops on a failed invariant (false, or an error evaluating it) or a deadlock, the host prints a shortest counterexample: TLC's text on stderr and the same trace as the run's JSON on stdout. The exit status and the `checker error: ...` message are unchanged.

```text
Error: Invariant NotSolved is violated.
Error: The behavior up to this point is:
State 1: <Initial predicate>
/\ big = 0
/\ small = 0

State 2: <FillBigJug>
/\ big = 5
/\ small = 0
...
```

```json
{"violation": {"kind": "invariant", "name": "NotSolved"},
 "trace": [{"state": 1, "action": "Initial predicate", "vars": {"big": 0, "small": 0}, "tla": {"big": "0", "small": "0"}},
           {"state": 2, "action": "FillBigJug", "slot": 1, "vars": {"big": 5, "small": 0}, "tla": {"big": "5", "small": "0"}}, ...]}
```

`kind` is `invariant`, `invariant evaluation error`, `invariant encoding overflow` or `deadlock`. In `vars`, sets and sequences are arrays, records are objects, and a function is an object when its keys are all numbers, all strings, all model values or all Booleans, else an array of `[key, value]` pairs, so no two keys collide. Strings and model values are both JSON strings, so `tla` gives each value as TLA+ text too.

The checking runs record nothing for a trace, so they keep their speed and the kernels are unchanged. Only after a run stops does the host explore the model again on the CPU (`host/src/trace.rs`), breadth first and only as deep as the failure, keeping each state with the index of its parent; level order does not depend on the thread count, so the trace is the same on any machine. The first state that fails as the run reported leads back to an initial state, which gives a shortest path. For an invariant that is the first state failing that invariant, even where another invariant fails at the same depth, since a run that stops early (a full table) may not have seen the rest of the level. `--no-trace` skips this, and `--trace-limit` (2^26 states by default) caps both the states it keeps and the successors it holds while expanding one level, so a wide level fails with a message instead of exhausting memory. A deadlock found in a level is still reported when expanding that level passes the cap.

Each step names its action as TLC does: the cfg's `NEXT` operator, or the last operator Next reaches through disjunctions, `\E` over constant domains, LETs and calls with constant arguments, with those arguments (`Send(p1,0)`). A conjunction, IF, CASE, `\A` or `\E` over a domain known only at run time ends the split, so those steps keep the enclosing name. A call with a state-dependent argument also ends it, named for the called operator without arguments (`Step`). TLC's location suffix (`line 68, col 18 ...`) is not printed.

Values print as TLC prints them: strings with `\"`, `\\`, `\n`, `\t`, `\r` and `\f` escapes, a function on strings as a record only when every key is a name (`[a |-> 1]` but `("node-1" :> 1)`), and a described set a state holds, such as `SUBSET {a}`, by its members (up to 4096 of them, then as its expression). Values print in the generator's sorted order. TLC prints set members and record fields in the order it first met them, so text can differ while the values are equal, and where several shortest paths exist TLC's search order can pick another one of the same length. `cargo xtask verify traces` compares traces with TLC's logs.

The generated model carries what this needs, behind `#[cfg(not(target_arch = "nvptx64"))]` so the device build never sees it: `VAR_NAMES`, `SLOT_NAMES` (each slot's action), and a `trace` module that decodes every packed variable through a `Visit` trait (`trace::var`), writes TLA+ text (`trace::fmt_var`, `trace::fmt_state`) with only `core::fmt`, and lists successors with the slot that built them (`trace::successors`).

## Visited set

There are two exact 64-bit fingerprint sets, shared by the CPU and GPU drivers:

- an open-addressed table of 8-byte slots
- a compact table of 64-byte buckets (`model/cset.rs`, `--compact <buckets>`), which stores each fingerprint as a remainder plus 4 placement bits, 40 bits an entry at 2^28 buckets or more. At 0.9 load that is 5.93 bytes a state, 12.6 GB for 2.13 billion states

Each BFS level is expanded, filtered against the set and then inserted, so inserts take no locks. A full table stops the run rather than dropping states.

States packed into fewer than 64 bits are mixed with a bijective 64-bit `fmix` seeded with bit 63 set (collision-free and never zero). Full 64-bit and multi-word states use a 64-bit fingerprint (mapping zero to one), so a hash collision could hide a state. The collision odds are not reported.

## Liveness

The generator splits each PROPERTY into conjuncts (`gen/src/liveness.rs`), unfolding definitions and expanding `\A` over constant domains:

- `[]P` for a state predicate P is checked as an invariant during the search
- a state predicate is checked on every initial state, and evaluated on no other state
- `[][A]_v` is checked as TLC checks it, `A \/ UNCHANGED v` with A first, on every transition Next generates (not on the stuttering steps the liveness checks add)

TLC checks the last two on initial states and transitions that CONSTRAINT and ACTION_CONSTRAINT prune, which the generated search never builds, so such a PROPERTY under a constraint is refused.
- any other temporal formula becomes a liveness check

A liveness check may use `[]`, `<>`, `~>`, `/\`, `\/`, `~`, `=>`, `\A` and `\E` over constant domains, IF over a state predicate, `WF_v(A)`, `SF_v(A)`, `[][A]_v`, `[]<><<A>>_v` and `ENABLED`. Anything else, such as a quantifier over a variable's value, `\EE`, temporal operators nested inside an action, or forms TLC refuses (`<><<A>>_v` outside `[]<>`, a PROPERTY that is `\A` over an empty domain), stops generation with an error naming the formula. A violated initial-state or `[][A]_v` conjunct is named after the innermost definition it comes from, as TLC names it. The SPECIFICATION's `WF_v(A)` and `SF_v(A)` conjuncts, also under `\A`, are its fairness, and any other temporal conjunct, such as `<>[][A]_v`, is assumed by every check.

Each check's negation is put in negation normal form and split into its top-level disjuncts, each conjoined with those assumptions and turned into a generalized Büchi automaton (a GPVW tableau, one acceptance set per `<>`). The model's `live` module, compiled for the host only, evaluates the atoms: state predicates and `ENABLED <<A>>_v` over a state, and `<<A>>_v` and `[A]_v` over a step. `ENABLED` enumerates A's branches as Next does, with no primed variable assigned in advance; a step atom enumerates A with every primed variable already set to the successor's value, so each assignment becomes a test. Inside a temporal formula `<<A>>_v` and `[A]_v` compare v first, so a step that leaves v unchanged never evaluates A. A branch's evaluation errors count only where no earlier branch already witnessed A, since TLC's search stops at the first. As in TLC, `ENABLED` inside an instantiated module (the fairness of `I!Spec` for `I == INSTANCE M WITH x <- e`) primes x as a variable of its own, not as `e'`, while `<<A>>_v` on a step evaluates `e'`.

`gen-cpu-bfs` then runs a breadth-first search that records the state graph (`host/src/liveness.rs`): dense state ids, each successor that passes CONSTRAINT and ACTION_CONSTRAINT as an edge, a stuttering self-loop on every state, and the atoms' values per state and per edge. Invariants, deadlock and errors are reported first, as in the plain search, so the state and transition counts match TLC's. Then, for each check, it builds the product of the graph with the tableau, finds its strongly connected components (iterative Tarjan), and looks for a fair accepting cycle. A component is fair when it meets every acceptance set and, for every weak fairness constraint, holds a state where `<<A>>_v` is disabled or an `<<A>>_v` edge. For strong fairness, a component with no `<<A>>_v` edge is narrowed to its states where A is disabled and searched again.

The run prints one JSON object. `"status"` is `"ok"`, `"liveness_violated"` with the `"property"` and a `"lasso"` (`stem` steps from an initial state to the cycle, and the `cycle`'s length), or `"property_violated"` with `"kind": "initial"` or `"action"`. Any status but `"ok"` exits with code 1. The lasso is the first fair cycle found, not the shortest, and its states are not printed. The graph and the products are held in RAM. A run whose graph or product outgrows three quarters of the memory available when it started stops with an error naming `--skip-liveness`. A model with liveness checks under SYMMETRY is refused, since a cycle of the quotient graph need not be one of any behavior. `--compact` refuses a model with liveness PROPERTIES unless it was run with `--skip-liveness`, and so does the GPU driver unless it runs the coloring pass below.

### The coloring pass

`--liveness-engine coloring` replaces the search above with one built from data-parallel steps (`model/fair.rs`, `host/src/fair.rs`): `gen-gpu-bfs` runs them as kernels and `gen-cpu-bfs` runs the same code on CPU threads. It is opt-in, and the GPU path has not yet run on a GPU. The kernels are built for the `model/gen/live_*` models, which also get the safety kernels `--skip-liveness` runs; `warpspec check --gpu` builds only the safety kernels for its spec.

Recording. The search gives each new state an id by bumping a counter and stores the state at that index, so each BFS level is a contiguous range of ids. Every step, each state's stuttering step included, is appended to an edge list with its source id, its target's slot in the fingerprint table and its step atom bits, which the model's `live` module evaluates on the device as it does on the host. The thread that claims a slot writes the new state's id beside it, and once the search ends one step turns each slot into an id. A successor reached through several actions stays one edge per action, which changes no verdict. Failures are reported in the CPU pass's order and at the same level, with the same counts. Where several states of one level break invariants, the lowest-numbered one is named, as the CPU pass does. The sweeps record steps in no fixed order, so a level with a `[][A]_v` failure or an atom error is searched again on one host thread, in the order a one-worker search meets its steps, to name the same conjunct or atom the CPU pass does; this runs only on that failure. The initial-state conjuncts are checked on the host in Init's order.

Checking. The product with each check's tableau is never built: cell `s * k + q` stands for state `s` and tableau node `q`, every array holds one word per cell, and each sweep runs one thread per graph edge, which walks the tableau's successors. A level-synchronous sweep finds the reachable cells with their depth and BFS parent. Strongly connected components come from coloring: each active cell takes its own id as its color, colors spread forward by atomic max until a sweep changes nothing, each cell whose color is its own id is a root, and a mark spread backward from it through cells of its color gives its component. The other cells take their color as a new label and go round again, every work set at once. Ids grow with BFS depth, so a stretch of the graph without cycles settles in one round. Each component's cells and internal edges set flags at its root by atomic OR, and the root decides as the search above does: no fair accepting cycle, one found, or, for strong fairness with no `<<A>>_v` edge, its states where A is enabled leave and the rest is decomposed again. The lasso is built as above, by breadth-first seeks inside the component, then checked against the recorded graph on the host (an initial start, a product edge at every step, a cycle that closes, meets every acceptance set and is fair) before it is reported, with its state ids in `extra.liveness.lasso_states`.

`--live-states` (at most 2^32 - 1, as state ids are 32 bits) and `--live-edges` size the recording (2^24 states and 2^27 edges by default), a size whose bytes do not fit is refused before anything is allocated, and an allocation the system refuses is an error; on the CPU threads the buffers take memory only as they fill. An edge takes 12 bytes and a word per 64 step atoms while recording; on the GPU, resolving trades its 8-byte slot reference for a 4-byte id. A state takes its words and a word per 64 state atoms, and each `--slots` slot 12 bytes. Each check's product takes 24 bytes per cell and a word per 64 component flags, for one check at a time.

`gen-cpu-bfs --liveness-engine cross` runs the search above and the coloring pass and fails unless they agree on the status, the property, the check and the state, transition and depth counts. `cargo xtask verify sweep-check --liveness-engine cross` does that for every model it checks. The `genlive` phase of `cargo xtask verify gpu-suite` runs the GPU pass on every `live_*` model, gates each verdict and count against the CPU pass and each run's model, requires every temporal failure to carry its whole lasso (state ids from an initial state through a cycle that closes, one more than each reported length), runs compute-sanitizer on a lasso and a passing run (each must also report its expected verdict), and times AbaAsynByz (5,843,977 states, three liveness properties).

## SYMMETRY

The cfg's permutations are closed into a group, as TLC does, and `fingerprint` hashes the least image of each state under the group. Distinct counts are TLC's orbit counts.

## Building for the GPU

The PTX is committed as `kernels/ptx/tla_gpu.sm_120.ptx` (sm_120, the RTX 50 series), so the GPU host builds with stable Rust and runs on an RTX 50-series GPU with a driver for CUDA 12.8 or newer (older GPUs cannot load sm_120 PTX and need the PTX rebuilt):

```bash
cargo run --release --manifest-path host/Cargo.toml --features gpu -- gen-gpu-bfs --model lm_c6
```

Rebuilding the PTX needs cuda-oxide at the pinned `NVIDIA/cuda-rust` revision, Rust 1.99.1, LLVM tools for that toolchain and a CUDA toolkit:

```bash
cargo xtask build install-oxide
cargo xtask build ptx sm_120   # or sm_89 for an L40S; older-arch PTX JITs forward onto newer GPUs
```

`gen-gpu-bfs` runs only the models `kernels/src/lib.rs` builds kernels for, and names the model when the PTX lacks them; the `trace_*` fixtures are CPU-only. The build refuses PTX that contains a `call`, and writes `ptxas -v` register and spill counts next to the PTX. The host embeds `tla_gpu.sm_120.ptx`, so to run PTX built for another arch, copy it over that file before building the host (`cargo xtask verify gpu-build --arch` does this, and points the host at each model's shard PTX through `TLAGPU_PTX`).

## Repository layout

| Path | Contents |
|---|---|
| `gen/` | The generator `tla-gpu-gen`: spec and cfg to a `no_std` Rust model |
| `model/gen/` | Generated models; `cargo xtask gen models` rewrites them |
| `model/ewd998.rs`, `model/lamport.rs` | Hand-written models the generator was measured against |
| `model/cset.rs` | The compact visited set |
| `model/fair.rs` | The coloring liveness pass's steps, run as kernels and on CPU threads |
| `cli/` | `warpspec`, the one-command CLI: generate, compile into a cached runner, run and report |
| `host/` | The CPU and GPU (`--features gpu`) BFS drivers; prints one JSON object per run |
| `kernels/` | The cuda-oxide kernel crate and the committed PTX |
| `specs/` | Specs and configs from tlaplus/Examples, local configs, and generator regression fixtures (`specs/regress/`) |
| `npm/` | The `warpspec` npm package, its three platform packages and `npm/scripts/npm.mjs`, which versions, stages, smoke-tests and publishes them |
| `skills/warpspec/` | Agent skill for modelling and checking with `warpspec check --json` |
| `xtask/` | Rust maintenance CLI (`cargo xtask`) for builds, model generation, sweeps, benchmarks, TLC oracles, feature scans and Modal GPU verification |
| `scripts/` | `install.sh` (end-user installer), `gpu_verify_modal.py` (Modal entrypoint) and `JfrSplit.java` (TLC JFR profiler helper) |
| `results/` | Raw JSON, TLC logs, sweep tables and profiles behind the published numbers |

The TLC and tla-mc oracle scripts expect `tla2tools.jar` v1.8.0, CommunityModules and tla-mc in the gitignored `tools/` and `third_party/`, and the tlaplus/Examples checkout in `corpus/examples`.

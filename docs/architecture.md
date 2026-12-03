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

CommunityModules and TLC's `TLCExt`, `Randomization` and `Bags` are built into the generator, so a spec that extends them needs no `--lib`. A `--lib DIR` module, or one in the spec's own directory, replaces the built-in module of the same name. Liveness properties are checked by `gen-cpu-bfs` only; to run such a spec on the GPU, or with `--compact`, generate and run it with `--skip-liveness`, which checks safety only.

### Remote checks

A CLI built with the `remote` feature also has `warpspec check --remote` (`cli/src/remote.rs`), which runs none of the above locally. It bundles the spec, its cfg and the modules beside it with `remote/client`, sends them to the gateway at `--remote-url` or `WARPSPEC_REMOTE_URL` with the key in `WARPSPEC_API_KEY`, and maps the answer onto the same verdicts, report and exit codes. The service generates and builds the model and runs `gen-gpu-bfs` on Modal, checks safety only, and returns TLC's totals without a trace, so the report's `stats` hold only `distinct`, `generated` and `depth`. [remote/README.md](../remote/README.md) describes the service, which is not deployed, and [remote/PROTOCOL.md](../remote/PROTOCOL.md) its wire protocol.

## Front end

`gen/` (`tla-gpu-gen SPEC CFG OUT.rs`) parses the spec with [tla-mc](https://crates.io/crates/tla-mc)'s parser. There is no SANY front end. The generator reads INIT and NEXT (or a SPECIFICATION of the form `Init /\ [][Next]_vars`, with any fairness conjuncts, possibly through definitions such as `LiveSpec == Spec /\ Fairness`), CONSTANTS, INVARIANTS, PROPERTIES, CONSTRAINT, ACTION_CONSTRAINT and SYMMETRY. PROPERTIES beyond `[]P` and the SPECIFICATION's fairness go to the liveness pass (below); `--skip-liveness` leaves them unchecked and names them in the model's notes. VIEW is refused, because TLC keeps the first state to reach each view, so its generated count depends on its exploration order.

TLC checks the ASSUMEs of the root module and of the modules it extends before it computes a state, and skips those of instantiated modules. The generator evaluates them at generation time and refuses one that is FALSE. An ASSUME it cannot evaluate, such as `N \in Nat` or one calling `Assert`, is left unchecked and named in the model's notes (unless it calls an operator refused below, which refuses the model); `warpspec check` reports these as `unchecked_assumptions` and warns after a pass. A cfg with neither SPECIFICATION nor INIT and NEXT, for a spec with no variables, only checks the ASSUMEs. There every ASSUME must evaluate to TRUE, every constant must have a value, every cfg substitution must name a definition and every INSTANCE must load, as TLC requires. The model then has no states.

A parameterized instance `P(x) == INSTANCE M`, defined at module level, is supported when each parameter is either a constant of `M` that `WITH` does not substitute, which `M` never binds, or a name `M` does not declare, so only the `WITH` expressions read it and `M` may use that name for its own bound variables and operators. A parameter may not redeclare a name of the module that defines `P`, as in TLA+. Each definition `Op` of `M` becomes `P/n!Op` for `n` parameters, with the parameters first. So `P(a)!Op(b)` reads `P/1!Op(a, b)`; the definitions take the parameters under names no TLA+ source can write (`P/1!/x`), so a name `M` binds never captures one. A use with the wrong number of arguments names nothing. `P(a)!Thm` names the statement of a theorem `Thm` of `M`. Nested uses such as `P(a)!Op(P(b)!Op2)` are refused.

`M` may declare variables, as in `C(c) == INSTANCE Chan WITH ch <- c` used as `C(a)!Send /\ C(b)!Idle`. A substitution `v <- e` that reads a parameter becomes `P/n!__sub_v`, taking the parameters too, so `v` in `M` reads `e` with the instance's arguments. Like TLC, `v' = e2` assigns the variable that `e` names after following the arguments, so `ch' = ch + 1` in `C(a)!Send` assigns `a'`; `UNCHANGED v` keeps that variable, and any other `v'` evaluates `e'`. A `v' = e2` whose `e` names no variable, such as `ch <- f[c]`, is a test of `e'`, which must then be assigned elsewhere, as in TLC. A substitution that reads no parameter is the same for every argument and is treated as for an unparameterized instance. An instance of `M` that `M` itself makes keeps its substituted variables in each copy, so stateful instances nest either way round. The generator refuses two cases: a parameter that names a variable of `M`, and an `ENABLED` stated inside `M`, as in the fairness of `P(a)!Spec` or an invariant `P(a)!CanGo`, over a substitution that reads a parameter. TLC primes `v` there as `M`'s own variable. `specs/regress/ParamStateInst.tla`, `ParamStateLive.tla` and `ParamNest.tla` cover these models.

An `ENABLED` that an instantiated module states, wherever it is evaluated, primes each variable that the `WITH` of an instance enclosing it substitutes as a variable of its own, unbound until the action assigns it, as TLC does: substitution does not reach the primes under `ENABLED`. With `I == INSTANCE C WITH c <- x, d <- x`, `I!CanGo` for `CanGo == ENABLED (c' = 1 /\ d' = 2)` holds. The substitutions of an instance that the stating module makes itself, and those in an action a caller passes in, still apply: if `M` makes `J == INSTANCE C WITH c <- w, d <- w`, then `ENABLED J!Step` stated in `M` is false, and so is `I!Check(I!Step)` for `Check(A) == ENABLED A`, since the caller's `I!Step` is substituted before the `ENABLED` sees it. A variable that a constant of the same name substitutes implicitly is primed as its own too. Expansion records these variables for each definition it produces (`Uses::fresh` in `gen/src/main.rs`), bare instances included, and every piece of that definition's code is mapped to them by address (`Gen::inst_scope`). An `ENABLED` starts with the variables of the code that states it (`Cx::fresh`). An argument or operator a caller passes keeps only those that also enclose the code it was written in (`Gen::narrowed`). Fairness works the same way, whether a definition states it or `I!Spec` writes it inline. Before, only fairness was evaluated this way, and an invariant read `I!CanGo` as `ENABLED (x' = 1 /\ x' = 2)` (`specs/regress/EnabledScope.tla`, `FairScope.tla`).

TLC replaces some operators of these modules with Java. Where the Java computes what the definition means, the generator stages the definition or, for `AreConnectedIn` (Graphs), `shiftR` and `Not` (Bitwise, on 32-bit ints, so they differ from the definitions for a negative argument), `LongestCommonPrefix` (SequencesExt) and `Reduce` (DyadicRationals), computes it the way the Java does. Bitwise's `^^`, `&` and `|` call the overridden helpers `Xor`, `And` and `Or`, so they are computed natively only when the Bitwise module is the built-in text. Native computation applies only when the module's operator is in scope unqualified and not replaced by a cfg substitution; through a named instance such as `D == INSTANCE DyadicRationals`, the generator stages the TLA+ definition and may refuse it. Where the Java does something the definition only stands in for, such as I/O (IOUtils, CSV, Json, CBOR), randomness (Randomization), the current trace or TLC's registers (TLCExt's `Trace`, `CounterExample`, `TLCGetOrDefault` and the like), a value cached from an earlier evaluation (TLCExt's `TLCCache`), or an order of its own (SequencesExt's `SetToSeq`, VectorClocks' `CausalOrder`), a model that evaluates the operator is refused; one that only extends the module still generates. This applies to a module of that name wherever its source comes from, as TLC binds an override by module and operator name. The list is `REFUSED` in `gen/src/bundled.rs`.

An INSTANCE is not expanded, so its definitions are unknown, when tla-mc's expansion would read differently from TLA+: `M`'s modules define a name twice (a LOCAL definition), a definition is named like tla-mc's `__sub_` helpers, `WITH` substitutes an operator constant that `M` applies by anything other than the operator of the same name, or a named instance's `M` defines an infix or prefix operator. Inputs TLC rejects are refused whether the instance is used or not, also inside a module that an unused instance loads. These include:

- a constant or variable of `M` that has no substitution, where nothing of that name is declared in the instantiating module or the modules it extends (a standard module's operators, such as Naturals' `Nat`, count);
- a variable whose implicit substitution is a definition with parameters;
- a variable substituted by an action or temporal formula, written in `WITH` or through a definition, including the definition that implicitly substitutes it (`ENABLED` of an action is a state predicate);
- a `WITH` that substitutes something other than a constant or variable of `M`, or substitutes one twice;
- a parameterized instance whose name, at any arity or as a plain instance or definition, or whose parameters repeat, or whose parameter is already a name of the instantiating module.

A definition declared after the INSTANCE that it implicitly substitutes in is still accepted, which TLC rejects. A `WITH x <- x` is refused when a module loaded after the instantiating one also declares `x`, as that can only hide a `LOCAL` `x` the substitution means.

The cfg's `X <-[M] Y` replaces `M`'s definition `X` by `Y`, and `X = [M]v` gives it the value `v`, wherever `M` is extended or instantiated, parameterized instances included. MCNano, for example, sets `NoHash = [Nano]NoHashVal` because Nano's `NoHash == CHOOSE h : h \notin Hash` has no value TLC can compute. `M` must define `X` itself, with no parameters of its own; a definition `M` takes from a module it extends or instantiates is refused. When the cfg gives one definition both forms, the substitution wins, in either order, as in TLC. A section keyword the cfg uses as a value, as in `Tag = {NEXT}`, starts no section, and the members of a set or tuple value must be separated by commas, as TLC requires. A scoped override can tell apart two definitions of one name that were alike, one of them `LOCAL`, which the generator then refuses as it does any such pair (`gen/src/cfg.rs`, `specs/regress/ScopedValue.tla`, `ScopedBoth.tla`).

## State layout

Each variable's type comes from a TypeOK-style `v \in S` invariant conjunct. Failing that, the generator uses the variable's Init values, widened by the values Next assigns until they stop growing. Integer ranges are tightened from CONSTRAINT and invariant bounds. A state past a CONSTRAINT bound is pruned. Every explored state is inside an invariant's bounds (a TypeOK range or a conjunct such as `x < 2`), but a successor may step past them and violate the invariant, which TLC reports. So the generator stages Next once with those bounds as written, then widens each to what one step reaches past it, at most `2^--int-bits - 1` values past it, and to the values Init gives. Such a successor is encoded, and the violation is reported as TLC reports it (exit 12) rather than as an encoding overflow; values it stores in another variable in the same step grow that variable's inferred universe too. A CONSTRAINT conjunct that is not a plain integer bound is checked at run time, before invariants (see below), so it could prune a widened successor and hide its violation; while a spec has one the invariant bounds stay as written. A sequence's elements widen only within their bit width, so a packed sequence keeps its room for an `Append`, and when the widened model fails to generate (a symmetry whose keys widened apart, say) the bounds stay as written; a violation there still stops the run as an overflow. An integer with no bound gets `--int-bits` bits (5 by default, at most 32 as TLC's integers are 32-bit) and a runtime overflow check, as does a value past a widened bound.

Bounded integers, enums, Booleans, bitsets over finite universes and bounded sequences are packed first-fit decreasing into a few `u64` words (`gen/src/ty.rs`). PaxosCommit's `msgs \in SUBSET Message`, for example, becomes a 215-bit set over the 215 messages its constants allow. A set of sequences, `v \in SUBSET Seq(S)`, takes its universe from invariant conjuncts that bound its members' lengths, such as `\A s \in v : Len(s) < N`; a member outside those lengths cannot be encoded and stops the run.

## Staged evaluation

Constants and constant-level definitions are folded at generation time (`gen/src/stage.rs`). What remains of each action becomes branch-light Rust over the state words. Runtime values the generator can't fold are tracked with what they may hold:

- integers carry an interval through arithmetic, IF arms, `Len` and `Cardinality`, so comparisons the interval decides fold away
- sets whose members are known only at run time become bitsets over a universe built from every value the operands may take
- Cartesian products, function sets, record sets and `SUBSET` of a runtime set stay as descriptions, enumerated only when a membership test or a quantifier needs them (at most 2^16 members)
- a constant filter `{E \in SUBSET Y : \A e \in E : P(e)}` over a listed `Y` whose `SUBSET` is too large to enumerate becomes `SUBSET {e \in Y : P(e)}` when `P` reads only the member `e` and is a Boolean that raises no error on each member of `Y`
- a constant `SUBSET B` is listed when `B` has at most 12 members and stays `SUBSET B` otherwise, whether written as `SUBSET` or reached by a filter or by listing, so equal powersets compare, count and test membership as equal; a listed powerset still encodes as a bitset over `B` and is tested for membership as one; an enum is tested against `SUBSET B` by which of its universe's values are members
- records whose fields differ and that are too many to list as an enum, such as the members of `[type : {"tok"}, q : Int] \cup [type : {"pl"}]`, pack as the index of their field set followed by every field any set has, with a field the record lacks packed as zero, so equal records encode the same. Reading a field the record may lack checks for it, as TLC fails there; comparisons and `IF` go by field set first, and `EXCEPT` changes only a field the record has. A CONSTRAINT on such a field stays a constraint rather than a bound on the packed field. Membership in a record set is tested as TLC tests it, field by field in name order, so a value is tested only where the names and values before it matched. A comparison or membership test TLC stops on, such as a record against an integer, a Boolean, a typed model value or `Nat`, is refused
- a function `[j \in 1..n |-> e]` with `n` a runtime integer becomes a packed sequence of `max(n, 0)` elements, each evaluated with its checks guarded by `j <= n`; it is stored, compared or selected against sequences of another element type element by element
- a RECURSIVE operator or recursive function whose argument is small and runtime-valued is split into at most 256 constant cases, each unrolled at generation time
- a LET definition, operator argument, zero-arity definition or call with constant arguments is staged once per branch and reused at every later reference (call by need), together with the checks its staging raised
- a quantifier, set filter or set map over a runtime bitset whose body is constant for each element becomes one mask operation per bitset word, not a chain over the elements, and a primeless `\E` counts its witnesses with one popcount per word

Constant arithmetic is checked, so overflow or division by zero fails generation.

Values compare as TLC compares them (`gen/src/cv.rs`), which decides what `CHOOSE` picks: the first element, in that order, that satisfies its body. Tuples, sets, records and functions are ordered by size first, then element by element: a set by its members in order, whether it is listed or described as a function set, product, record set or `SUBSET` (the generator refuses a model that compares two sets of one size it cannot both list, up to 65,536 members each, or that compares one set held in two forms, such as `SUBSET {}` and `{{}}`, since it cannot then follow TLC's order), a record by its field names and then its values, a function by its domain and then its values. A tuple, a record and a function compare with each other as functions, an untyped model value comes before any other value, and a function whose domain is a nonempty set of strings is the record with those fields, so `[a |-> 0] = [i \in {"a"} |-> 0]`. Every universe lists its members in this order, and ranging over a runtime set, including `SUBSET` of one, follows it. Strings and record field names are ordered lexicographically, where TLC orders them by when it first met them, so a `CHOOSE` between two strings, or between records of the same size with different field names, can pick differently.

## One emit site

`Next` is unrolled into slots following TLC's forking rules: `\/`, `\E`, `x' \in S`, IF and CASE fork. A fork whose subformula has no primes gives the same successor on every branch, so it becomes a guard plus a multiplicity, and the generated count still matches TLC's. Init forks the same way, but TLC counts only its distinct states as generated, so a state two Init branches reach counts once. Each state computes an enabled-action bitmask. A loop then runs one builder per set bit and sends every successor through a single fingerprint, insert and append site.

An action-level `\E` over a large runtime domain does not unroll. When the domain is `SUBSET S` of a runtime set with more than 4 candidates (out of a universe of at most 63 elements), a runtime range `a..b`, or a product of runtime ranges, spanning more than 8 values in all, the branch becomes one family slot with a loop level per domain (at most 4 nested). The builder of a family slot reads the value of each level from a cursor, builds that successor and steps the cursor like an odometer; subsets are walked in increasing order from the empty set, as TLC enumerates them. The emit loop calls the builder again until the cursor is done, so there is still one emit site. Guards that read a level's value move from the enabled mask into the builder. A body the loop cannot stage, or one whose fork count would depend on a LET function or recursive operator applied to a level's value, unrolls as before, and an `\E` inside ENABLED or inside a primeless subformula (which is counted, not forked) never loops. In bcastByzNoBcast, `\E newMessages \in SUBSET (sent \cup ByzMsgs)` over 10 candidate messages becomes a loop in each of 40 slots instead of 1,024 slots each.

The obvious design, with an emit at every action, was instruction-cache bound on the GPU and 7× slower on LamportMutex. `--inline` runs that design for comparison.

## Errors and refusals

The generator is designed to stop with an error naming any construct it cannot lower rather than emitting an approximate model; the TLC sweep checks that goal on the corpus. Text from the spec or cfg (labels, notes, names, string and model values) reaches the generated Rust only through `gen/src/text.rs`: comments escape everything outside printable ASCII, string literals escape quotes and backslashes too, and the trace module's template is filled in one pass, so no spec text can end a comment or literal and be compiled (`specs/regress/HostileText.tla` and `gen/tests/hostile_text.rs` check this). At run time:

- a value outside its encoding, a full fingerprint table or a full frontier stops the run (with `--spill`, an overflowing level table or candidate buffer reruns the states in shorter spans instead; see Visited set)
- an `Assert` that fails, or a function applied outside its domain, stops the run
- ACTION_CONSTRAINT prunes a transition after it is generated, as TLC does
- CONSTRAINT prunes a successor state before invariant checking (unlike TLC, which checks invariants on a successor before pruning it from the queue). A conjunct such as `x <= 3` becomes a bound on the variable's type only while every conjunct before it is a bound too: TLC evaluates conjuncts in order, so a conjunct after one that stays a constraint stays a constraint, and an error TLC raises in the earlier one, such as reading a field a record may lack or dividing by zero, is not skipped by a bound that prunes the successor or narrows the types the earlier one is staged under

Invariants are checked in cfg order, `[]P` properties after them. `invariants_hold` returns 0 or the index of the first that fails into the model's `INVARIANT_NAMES`, so a violation reports `invariant violated: <name>`; a `[]P` property reports the PROPERTY's name. When states at the same depth fail different invariants, the CPU and GPU drivers report the one earliest in the cfg, which can differ from the one TLC reaches first. A failed `Assert`, out-of-domain function or sequence read, 32-bit integer overflow, division or modulo by zero or a negative, CASE with no true arm and no OTHER, or CHOOSE that no element of its domain satisfies inside an invariant reports `error evaluating invariant <name>`. Such checks are guarded as TLC's evaluation order guards them: by the operands of `/\`, `\/` and `=>` evaluated first, by the conditions of the IF and CASE arms they sit in, and in a quantifier, CHOOSE, set filter or set map by membership and short-circuiting. A quantifier, CHOOSE or `ENABLED` walks its domain in that value order. `x' \in S` takes it only for a set TLC builds as a value (written out, mapped, a range, or a union, intersection or difference of those); a lazy union, such as one with a set of tuples, lists its left operand first, as TLC's enumerator does, and other lazy sets keep value order. Of several bounds the first varies fastest, every bound's domain is computed even after an empty one, and an action-level `\A` takes its first instance and then the rest last first, as TLC's list of conjuncts to come does. Over a domain known only at run time, a search for a witness forks on its first member, or, when the body neither primes nor forks, tests the instances in that order as one guard, so its size stays linear; successor enumeration keeps value order there. An action `P => Q` walks Q as an action where P holds, as TLC does. An error raised while computing the domain of a quantifier, CHOOSE, set filter, set map, function or `x' \in S`, or a domain that is no set, holds even when the domain comes out empty. `ENABLED A` searches A's branches in TLC's order, primeless disjuncts that can fail included, and an error in a branch counts where the conditions around the `ENABLED` and the guards evaluated before the error hold and no earlier branch witnessed A, since TLC's search stops at the first witness. Inside an action, errors raised before later guards are checked in probe slots under only the guards that preceded them, and are reported as `encoding overflow`. A failed invariant or a deadlock prints a counterexample trace (below); an `encoding overflow` does not.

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

Values print as TLC prints them: strings with `\"`, `\\`, `\n`, `\t`, `\r` and `\f` escapes, a function on strings as a record only when every key is a name (`[a |-> 1]` but `("node-1" :> 1)`), and a described set a state holds, such as `SUBSET {a}`, by its members (up to 4096 of them, then as its expression). Values print in the generator's value order (above). TLC orders strings, and so set members that are strings and record fields, by when it first met them, so text can differ while the values are equal, and where several shortest paths exist TLC's search order can pick another one of the same length. `cargo xtask verify traces` compares traces with TLC's logs.

The generated model carries what this needs, behind `#[cfg(not(target_arch = "nvptx64"))]` so the device build never sees it: `VAR_NAMES`, `SLOT_NAMES` (each slot's action), and a `trace` module that decodes every packed variable through a `Visit` trait (`trace::var`), writes TLA+ text (`trace::fmt_var`, `trace::fmt_state`) with only `core::fmt`, and lists successors with the slot that built them (`trace::successors`).

## Visited set

There are two exact 64-bit fingerprint sets, shared by the CPU and GPU drivers:

- an open-addressed table of 8-byte slots
- a compact table of 64-byte buckets (`model/cset.rs`, `--compact <buckets>`), which stores each fingerprint as a remainder plus 4 placement bits, 40 bits an entry at 2^28 buckets or more. At 0.9 load that is 5.93 bytes a state, 12.6 GB for 2.13 billion states

Each BFS level is expanded, filtered against the set and then inserted, so inserts take no locks. A full table stops the run rather than dropping states.

States packed into fewer than 64 bits are mixed with a bijective 64-bit `fmix` seeded with bit 63 set (collision-free and never zero). Full 64-bit and multi-word states use a 64-bit fingerprint (mapping zero to one), so a hash collision could hide a state. The collision odds are not reported.

### Spilling to host memory and disk

`--spill <dir>` (with `--compact`) lets a run outgrow the compact set and the frontier buffers, so one 32 GB GPU can check more states than fit in its memory. It is opt-in: without it nothing below runs. The search stays exact and level-synchronous; only where visited fingerprints and frontier states live changes (`host/src/spill.rs`). Exact here means what it means for the plain search and for TLC: states are told apart by their 64-bit fingerprints, so two distinct states with the same fingerprint count once. At n states the chance that any two collide is about 1 − e^(−n²/2^65): 3% at 10^9 states, but about 49% at 5×10^9 and 93% at 10^10, so counts past a few billion states can fall short of TLC's by a state or two.

The visited set becomes two tiers:

- the hot tier, the compact set in device memory (or, for `gen-cpu-bfs`, in host memory)
- spilled runs: sorted, deduplicated arrays of 64-bit fingerprints, each held in host memory or, once host memory is used up, in a file under `<dir>`

A state is visited when either tier holds it. When inserting a batch of new states would take the hot tier past 0.85 of its entries, the hot tier is flushed first: its buckets are copied to the host in pieces, each entry is turned back into its full fingerprint (`cset::Geo::key`: the bucket, `c` and `d` give the key's home bucket, which fixes the top bits, and the remainder gives the rest), each piece is sorted into a run, and the hot tier is zeroed. An insert that still finds no entry flushes and retries the batch on the empty set. Runs merge in pairs whenever the newer of the last two is at least half the size of the older one (a binary counter), so a run of n fingerprints keeps O(log n) runs and rewrites each fingerprint O(log n) times; merging drops a fingerprint that two runs both hold.

The frontier is a queue of chunks of packed states, each in host memory or appended to the level's one file under `<dir>`. A level runs chunk by chunk through the existing kernels, with no PCIe random writes:

1. expand: upload a chunk, run the model's expand kernel into the candidate buffer through the level table (which removes duplicates within the level, as in the compact search), and run the filter kernel against the hot tier. The candidates the hot tier lacks (the misses) are copied to the host. A chunk is expanded in spans of states. If the level table or the candidate buffer overflows, the span's results are dropped (counts are collected per span, so nothing is counted twice), the level table is cleared, and the span is run again at half the length (on the GPU, a level table that still held earlier spans' keys is first given one more try at the same length, empty); the span doubles back, up to a chunk, after 16 expansions in a row that fit. A single state that still overflows stops the run with `table full`, after any deadlock or failed invariant its expansion had already found. On the GPU the level table is also cleared once it is half full and at the end of each level; on the CPU it is cleared after each span, and an insert that takes over 64 probes counts as an overflow, since linear probing near full load would cost up to the table's size per insert
2. drain, once a batch of misses has gathered (checked after every span) and at the end of the level: the misses' fingerprints are sorted (a parallel sort partitioned by their top bits), duplicates within the batch are dropped, and the rest are looked up in the runs: those in host memory first, then those in files newest first, each only for what the runs before it lack. A run in host memory is searched by galloping from the previous query; a run in a file has a fence index of its first key per 512 keys (4 KiB), so a batch reads only the blocks that hold queries, coalesced into sequential reads, and a batch as large as the run reads it once from front to back
3. the misses no run holds are new: they are appended to the next level's frontier in the order they were found, and uploaded to the hot tier with the existing insert kernel

Inserting each batch before the next chunk is filtered keeps every new state unique: a later copy of it in the same level hits the hot tier, a run, or the same batch. The kernels' phases stay separate (the filter reads the hot tier and the insert writes it in different launches), so inserts still need no locks. Invariants are checked where the compact search checks them, deadlock is found on expand, and a level's errors are reported once the whole level has run, in the order the engine's plain search reports them: the expansion's first (deadlock, a full table, and on the GPU, whose expand kernel checks invariants, the invariants), then the invariants the CPU checks on the states the expansion reached. So a level reports the same verdict and invariant as the plain search on the same engine.

`--spill-ram <bytes>` (default: half the memory available when the run starts, read from `/proc/meminfo`, so other systems must pass it) bounds the host memory that runs, frontier chunks and the file runs' fence indexes take; past it runs and chunks go to files, while fence indexes (8 bytes per 512 keys, 156 MB at 10^10 keys) stay in memory and only push everything else out. Working memory comes on top: one batch of misses plus at most one span's worth past it (their states and 16 bytes each for sorting), one frontier chunk being filled, and one piece of a flush. A batch holds at least 2^16 misses (and at least a chunk's worth), or a quarter of `--spill-ram` when that is more; a flush piece holds a quarter of `--spill-ram` of fingerprints, at least 2^16. Every file goes in a directory of the run's own inside `<dir>` and is unlinked as soon as it is created, so a killed run leaves at most that empty directory.

On the GPU, `--frontier` sizes the chunk buffer, `--candidates` the candidate and miss buffers, and `--slots` the level table, so device memory is fixed whatever the level width; the hot tier is `--compact`. `gen-cpu-bfs` runs the same level loop with the CPU twins of the kernels, `--slots / 8` states a chunk, and its hot tier in host memory; with a tiny `--compact` and `--spill-ram 0`, every level flushes and every run and frontier chunk goes through files, which is how the tier is tested on the CPU (`host/tests/spill.rs` and `cargo xtask verify sweep-check --spill`).

At 8 bytes a fingerprint, 10 billion states take 80 GB of runs. A merge keeps both of its inputs until its output is written, so the disk under `<dir>` needs room for up to twice the runs (160 GB at 10 billion states), plus the frontier's current and next levels. Once a run exists, every hot-tier miss is looked up in the runs, and a batch as large as a run streams the whole run, so a level costs about one pass over the runs per batch; the biggest batch host memory allows keeps that to one pass per level. Right after a flush the hot tier is empty and every duplicate of a recent state misses it, so those levels read the newest run in full.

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

The run prints one JSON object. `"status"` is `"ok"`, `"liveness_violated"` with the `"property"` and a `"lasso"` (`stem` steps from an initial state to the cycle, and the `cycle`'s length), or `"property_violated"` with `"kind": "initial"` or `"action"`. Any status but `"ok"` exits with code 1. The lasso is the first fair cycle found, not the shortest: its stem is a shortest path in the product to the component, and its cycle walks to each acceptance set and fairness witness in turn and back. Unless the run has `--no-trace`, a violated temporal property's lasso is decoded (`trace::Lasso`, `trace::render_lasso`): its states go to stderr as TLC prints a liveness counterexample (`Error: Temporal property P was violated.`, the numbered states, then `Back to state N: <A>`, or `State N: Stuttering` when the last state repeats forever) and into the JSON as `"counterexample": {"stem": [...], "cycle": [...], "back_to": {"state", "action", "slot"}}`, each state shaped like a safety trace's step. Stuttering steps the product takes between tableau nodes are dropped, so `stem` and `cycle` count distinct steps of the behavior. The tests in `host/src/liveness.rs` compare these lassos with TLC's for the `live_*` fixtures. The graph and the products are held in RAM. A run whose graph or product outgrows three quarters of the memory available when it started stops with an error naming `--skip-liveness`. A model with liveness checks under SYMMETRY is refused, since a cycle of the quotient graph need not be one of any behavior. The GPU driver and `--compact` refuse a model with liveness PROPERTIES unless it was run with `--skip-liveness`.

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
| `syntax/` | `warpspec-syntax`, a Rust port of SANY's parser and semantic checks ([docs/syntax.md](syntax.md)); not yet used by `gen/` |
| `model/gen/` | Generated models; `cargo xtask gen models` rewrites them |
| `model/ewd998.rs`, `model/lamport.rs` | Hand-written models the generator was measured against |
| `model/cset.rs` | The compact visited set |
| `cli/` | `warpspec`, the one-command CLI: generate, compile into a cached runner, run and report |
| `remote/` | The remote GPU service, not yet deployed: its Rust client (`client/`, used by the CLI's `remote` feature), the Cloudflare Worker gateway (`worker/`) and the Modal backend (`modal/`) |
| `host/` | The CPU and GPU (`--features gpu`) BFS drivers; prints one JSON object per run |
| `kernels/` | The cuda-oxide kernel crate and the committed PTX |
| `specs/` | Specs and configs from tlaplus/Examples, local configs, and generator regression fixtures (`specs/regress/`) |
| `npm/` | The `warpspec` npm package, its three platform packages and `npm/scripts/npm.mjs`, which versions, stages, smoke-tests and publishes them |
| `skills/warpspec/` | Agent skill for modelling and checking with `warpspec check --json` |
| `xtask/` | Rust maintenance CLI (`cargo xtask`) for builds, model generation, sweeps, benchmarks, TLC oracles, feature scans and Modal GPU verification |
| `scripts/` | `install.sh` (end-user installer), `gpu_verify_modal.py` (Modal entrypoint) and `JfrSplit.java` (TLC JFR profiler helper) |
| `results/` | Raw JSON, TLC logs, sweep tables and profiles behind the published numbers |

The TLC and tla-mc oracle scripts expect `tla2tools.jar` v1.8.0, CommunityModules and tla-mc in the gitignored `tools/` and `third_party/`, and the tlaplus/Examples checkout in `corpus/examples`.

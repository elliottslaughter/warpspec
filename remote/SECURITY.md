# Untrusted-input security review

`warpspec check --remote` runs anonymous users' `.tla` and `.cfg` files through `tla-gpu-gen`,
compiles the Rust it emits with rustc and cuda-oxide, and runs the binary on a GPU. This file
records what can go wrong in that pipeline, what the remote service does about each risk today,
and what has to change in `gen/` before the endpoint opens to the public.

Reviewed at commit `9742971`: all of `gen/src/emit.rs` and `gen/src/main.rs`, and the parts of
`stage.rs`, `act.rs`, `cv.rs`, `ty.rs`, `sym.rs` and `pinst.rs` they lead to, plus tla-mc 0.2.2's
lexer. Findings marked **confirmed** were reproduced with the generator under `ulimit -v` and
`timeout`; the PoC specs are in `_scratch/audit-poc/` (not committed).

## Summary

| # | Severity | Finding | Fixed in `gen/`? | Contained by `remote/`? |
|---|---|---|---|---|
| 1 | Critical | User text written unescaped into Rust comments, so a spec can inject code | Yes: `gen/src/text.rs` (c7431ab) | Yes: denylist plus sandboxed containers, kept as defense in depth |
| 2 | High | Deep nesting overflows the generator's stack | No | Yes: separate process, reported as `unsupported` |
| 3 | High | Constant ranges and products are materialized without a bound | No | Yes: 4 GiB address-space limit and 30 s timeout |
| 4 | Medium | Module files are read through symlinks, and errors print absolute paths and file text | No | Yes: flat names, fresh directory, path scrubbing |
| 5 | Medium | The 16 MiB output cap is checked only after the whole file is built | No | Yes: 1 MB model cap, file-size limit, build timeouts |
| 6 | Low | Limits are enforced by aborting, and large `--int-bits` values wrap silently | Partly: `--int-bits` is limited to 1..=32 (c7431ab); limits still abort | Yes: `int_bits` is limited to 2..=16 by the protocol |

Finding 1 is fixed in `gen/` on master (c7431ab); the remote denylist stays as defense in depth.
Everything else is contained by the remote pipeline but is worth fixing at the source.

## 1. Code injection through slot labels and comments (critical, confirmed; fixed in c7431ab)

**Status:** fixed on master by c7431ab. Every comment, string literal and name the generator
writes into Rust now goes through `gen/src/text.rs`, which escapes line breaks, quotes,
backslashes and everything outside printable ASCII (so no text-direction control reaches rustc),
and the trace module's template is filled in one pass, so a spec string that spells a
placeholder such as `@UNIVS@` is no longer expanded inside a string literal. The regression
fixture `specs/regress/HostileText` tries to break out of labels and strings, and
`gen/tests/hostile_text.rs` compiles its generated model with rustc. The remote denylist and
sandboxing below stay in place as defense in depth. The analysis that follows describes the
generator as reviewed at `9742971`, before the fix.

`gen/src/emit.rs:348` writes each slot's label into the file as `//! - {k}: {label}`, and
`gen/src/emit.rs:417` writes it again as `// {label}` inside `enabled()`. Labels are built from
staged values: `gen/src/act.rs:462` formats operator arguments (`format!("{n}({argl})")`) and
`gen/src/act.rs:511` formats `x' = v` choices (`format!("{v}'={x}")`), both with `CV`'s `Display`,
which writes a string literal with no escaping (`gen/src/cv.rs:413`, `CV::Str(s) => write!(f, "\"{s}\"")`).
TLA+ strings may contain `\n`, so a string ends the comment and the rest of it becomes Rust.

```tla
A(m) == x < 2 /\ x' = x + 1
Next == A("\npub const LEAK: &str = include_str!(\"/etc/hostname\");\n//")
```

The emitted file then contains, at module level and outside any comment:

```rust
//! - 0: A("
pub const LEAK: &str = include_str!("/etc/hostname");
//")
```

The label block at `emit.rs:346-349` comes before the `#![allow(...)]` at `emit.rs:350`, so inner
attributes can be injected too, and the copy at `emit.rs:417` puts the injected lines inside a
function body, where they run whenever the model expands a state. From there a spec can read any file the
compiler can (`include_str!`, `include_bytes!`, `#[path] mod`), read the build environment
(`env!`), and, since the model is compiled into the `std` host crate, run arbitrary code on the GPU
machine (`::std::process::Command`, `asm!`). The other comment writers have the same problem:
`emit.rs:320-338` writes the type table and the notes (which quote unevaluated ASSUMEs) the same way.

What `remote/` does now:

- `warpspec_remote.pipeline.forbidden_constructs` refuses any generated model that names
  `include*!`, `env!`, `option_env!`, `asm!`, `std`, `core`, `alloc`, `crate`, `super::super`,
  `extern`, `mod`, `macro_rules`, `proc_macro`, the attributes `path`, `link*`, `export_name`,
  `no_mangle`, `used`, `naked` or `unsafe`, or any inner attribute other than `#![allow(...)]`. It
  skips lines that start with `//`: injected text must begin a line of its own to leave a comment,
  and a line that starts with `//` is never code, while generated layout tables name spec variables
  such as `alloc`. It also skips the exact lines the generator emits for its inline `trace` and
  `live` modules (`pub mod trace {`, `pub mod live {`, `use core::fmt::{self, Write};`), whose
  single-level `super::` paths reach only the model and the host module that includes it, and the
  `VAR_NAMES`, `SLOT_NAMES` and `INVARIANT_NAMES` tables when a line holds nothing but string
  literals in the table's own syntax, since variables, actions and invariants may be named `alloc`
  or `std`. The generator writes those names with `{:?}`, so each is one Rust string literal with
  its quotes and backslashes escaped, and the scan reads a literal the way rustc does.
  Generated models use none of the refused constructs outside comments: every committed model in
  `model/gen/` passes (`tests/test_pipeline.py`), as do all 239 models master's generator
  produces from the `.cfg` files under `specs/` and the Examples corpus (67 of them carry
  PROPERTY checks and are refused as unsupported unless the request sets `skip_liveness`). The
  PoC above, run through the real generator, is refused before any compiler starts.
- The functions that touch user input (`build_model`, `run_l40s`, `run_h100`) have no secret, no
  Volume, no network (`block_network`), no Modal API access (`restrict_modal_access`), and each
  container serves one input and is then discarded (`single_use_containers`). Their subprocesses
  get an allow-listed environment (`pipeline.ENV_ALLOW`). Injected code that got past the denylist
  could read only the public source tree and toolchains baked into the image, and use at most one
  check's CPU and GPU time.
- The binary a build produces goes back through `check_job`, the only function that writes to the
  cache Volume, so injected code can't poison other users' cached builds. Those functions and
  `check_job` are defined with `allow_pickle=False`, so results cross as plain data (CBOR) that
  `check_job` parses (`pipeline.compile_from_wire`, `pipeline.run_from_wire`), never as a pickle
  that would run code in `check_job` when it is read.

The denylist was a stopgap before the fix in `gen/`, and is now defense in depth. It can't
recognize code that only corrupts the check's own process, so a generator bug that let text
through would make a result only as trustworthy as the spec that produced it: injected code could
report any verdict for its own check, though not for anyone else's.
**Fix in `gen/` (done in c7431ab, through `gen/src/text.rs`):** never write user-derived text into the file raw. Give `CV` a separate formatter
for comments that escapes everything outside printable ASCII (`{:?}` on strings is enough), and
pass every label, type description and note through one `comment_line()` helper that drops
`\r`, `\n` and non-ASCII characters. A regression fixture with the PoC above should then generate
a model that `forbidden_constructs` accepts and that compiles.

## 2. Stack overflow on deep nesting (high, confirmed)

Nothing bounds the depth of the AST walk. `MAX_CALL_DEPTH` (`gen/src/stage.rs:388`) only bounds
operator-call nesting. An `Init == x = ((((...1...))))` with 200,000 parentheses overflows the stack in
tla-mc's parser and again in `stage.rs`'s evaluator, and the process aborts with SIGABRT.

Remote containment: the generator runs as its own process with a 30 s timeout. A signal becomes a
`status: "unsupported"` response ("the generator stopped with SIGABRT ..."), and that refusal is
cached, so repeating the spec costs nothing.
**Fix in `gen/`:** count nesting depth while parsing and evaluating and fail past a fixed bound (e.g. 2,000),
or run generation on a thread with a known stack size and return an error before it runs out.

## 3. Unbounded constant folding (high, confirmed)

`gen/src/stage.rs:6026-6029` folds a constant `lo..hi` into a `Vec` of every member before any
size check; `MAX_RANGE` (`stage.rs:56`) only applies to runtime ranges. `Cardinality(1..4000000000)`
asks for 128 GB and aborts; `1..30000000` takes 1.9 GB and 4.8 s. `CV::elems` (`gen/src/cv.rs:167`
onward) multiplies out function sets, products and record sets with no bound; only `SUBSET` is
capped, at 20 elements (`cv.rs:214-219`).

Remote containment: the generator runs under `RLIMIT_AS` of 4 GiB and a 30 s wall clock, so it
fails fast with an allocation error, which becomes `unsupported`.
**Fix in `gen/`:** apply `MAX_RANGE` to constant ranges at `stage.rs:6026` and check the product
of the factor sizes against a bound before enumerating in `cv.rs`.

## 4. Symlinks, absolute paths and file text in errors (medium, from reading only)

`gen/src/main.rs:191-197` looks a module up as `<dir>/<Name>.tla`, then in each `--lib` directory,
and reads the first file that exists, following symlinks. Module names are identifiers (tla-mc's
lexer only accepts `[A-Za-z0-9_]`), so a name can't contain `/` or `..`. A symlinked
`Foo.tla` in an uploaded directory would still be read, and errors quote the absolute path
(`main.rs:207`, `222`, `225`) and the offending token from the file.

Remote containment: the protocol only allows flat names matching `[A-Za-z0-9_]{1,64}\.(tla|cfg)`.
`pipeline.write_spec` writes each file with `O_CREAT | O_EXCL` into a directory it just created, so
no symlink can exist there. `--lib` names only the image's CommunityModules. `pipeline.scrub` cuts
every absolute path in a message to its last component before it reaches a caller. On the client,
`warpspec-remote-client`'s bundler refuses a module or default config that resolves outside the
spec's directory, so a downloaded spec with a planted symlink can't make a user upload, say,
`~/.ssh/id_rsa`.
**Fix in `gen/`:** canonicalize module paths and refuse ones outside their search directory, and
print paths relative to the spec directory.

## 5. Output size is checked after the fact (medium, from reading only)

`gen/src/main.rs:1265-1276` builds the whole file in memory and only then compares it against
16 MiB. `MAX_TEMPS` (`stage.rs:392`) bounds temporaries, but a model under all the generator's
limits can still take rustc or cuda-oxide many minutes (`scripts/gpu_verify.py` skips models over
1 MB for this reason).

Remote containment: models over 1,000,000 bytes are refused before any compiler runs. The generator
runs with `RLIMIT_FSIZE` of 32 MiB, and the PTX and host builds each get 90 s and are then killed
with their whole process group.

## 6. Aborts and `--int-bits` (low)

Several of the generator's limits end it with `abort` rather than an error, and `ty.rs:344-349`
shifts `1i64 << slack`, which wraps for 64 or more bits in release builds. The remote protocol
accepts `int_bits` only in 2..=16, and the generator is always a child process whose crash is
reported as `unsupported`.

## Checked and found safe

- `INVARIANT_NAMES` is written with `{:?}` (`gen/src/emit.rs:483`), so names are escaped.
- Identifiers that reach code (fields, enum keys, layout names) are `[A-Za-z0-9_]` by tla-mc's
  lexer. String and model values become enum indices in code (`stage.rs:1177-1197`); they reach
  the file raw only inside comments, which is finding 1.
- Module names can't express a path, so EXTENDS and INSTANCE can't traverse directories (finding 4
  covers symlinks).
- Constant arithmetic is checked for overflow (`stage.rs:996`) and division by zero
  (`stage.rs:1128-1140`).
- SYMMETRY groups are capped at 40,320 permutations (`sym.rs:17`, `82`), runtime ranges at 2^16
  (`stage.rs:56`), runtime value sets at 4,096 (`stage.rs:489`), and type widening at 64 rounds
  (`main.rs:1262`).
- `rewrite_cdot` (`main.rs:79-127`) skips strings and comments correctly.

## Service-level controls

These are in `remote/` itself and don't depend on fixes in `gen/`:

| Risk | Control |
|---|---|
| Direct calls to the Modal endpoint | Bearer token from the `warpspec-remote-auth` Secret, compared in constant time; every route but `/v1/health` requires it |
| Oversized or malformed requests | 512 KiB body limit, read with a byte cap at the Worker and again at Modal; strict schemas on both sides refuse unknown fields |
| A runaway bill | Each caller and the service as a whole have daily GPU-second budgets. A check reserves its largest possible charge (135 s) when admitted, and is settled to `gpu_ms` plus a 15 s container overhead plus a quarter of its build time, so builds that never reach a GPU still spend budget. A timeout at either hop, a job the backend lost, a malformed answer or an abandoned job is charged the full reservation. Per-caller sliding-window rate limits and an in-flight cap apply on top, polls of a running job are limited to one a second, and Modal's `max_containers` caps concurrency per function |
| One caller reading another's results | The gateway records which caller submitted each job and answers 404 to everyone else; job ids are also unguessable Modal function-call ids |
| Cache growth | `prune_cache` runs daily and deletes entries older than 14 days, then the oldest until the rest fit in 20 GiB. A failed cache write is logged and the check goes on |
| Cache poisoning | Only `check_job` mounts the cache Volume. Entries are content-addressed by SHA-256 of the files, generator options, deploy fingerprint (git revision, uncommitted build inputs, CommunityModules hash) and PTX arch, written to a temporary directory and renamed into place, and each binary's SHA-256 is checked on load |
| Secrets in subprocesses | Every subprocess gets an allow-listed environment, so `MODAL_AUTH_TOKEN` and Modal's own credentials never reach the generator, compilers or binary |
| Server details in errors | ANSI codes are stripped, absolute paths are cut to file names, messages are truncated to 4,000 characters, and unexpected exceptions become a bare `internal` error |
| A compromised or broken backend | The Worker decodes every backend answer against the protocol and re-encodes it, so clients never get anything outside the schema |

Not covered yet: abuse detection beyond rate limits (e.g. many API keys from one account), and
Modal's proxy auth (`requires_proxy_auth`) in front of the bearer token. Without it, anyone who
finds the `*.modal.run` URL can make the `api` function answer `401`s. That costs web-container CPU
time but never a build or a GPU. Turning it on means a Modal proxy token pair as two more Worker
secrets, sent as `Modal-Key` and `Modal-Secret` headers.

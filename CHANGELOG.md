# Changelog

## Unreleased

- Fix spec strings that spell a trace-template placeholder (`@UNIVS@`, `@ARMS@`, `@BUILD@`) being expanded inside a generated string literal, which broke the build or could splice spec text into code; all spec-derived text in generated Rust now goes through one escaping module
- `--int-bits` accepts only 1 to 32 (TLC's integers are 32-bit) in both `warpspec` (which took up to 63) and `tla-gpu-gen` (which had no limit, so 64 or more wrapped the integer bounds computed from it)
- Add `warpspec check --frontier N` to size the GPU frontier buffers (states per buffer, `2^24` by default; it also sizes the candidate buffer under `--compact`). A full frontier or candidate buffer now stops as a capacity error with a hint to raise it
- Add the remote GPU service in `remote/` (a Cloudflare Worker gateway, a Modal backend and a Rust client) and `warpspec check --remote [--remote-url URL] [--gpu-tier l40s|h100]`, behind the CLI's non-default `remote` feature. The service is not hosted yet, so the default CLI is unchanged
- `warpspec check --json` writes `stats` with `distinct`, `generated` and `depth` first; a remote check's `stats` hold only those three
- Print the states of a liveness counterexample: the stem and cycle as TLC prints them, ending in `Back to state N: <Action>` or `State N: Stuttering`, and as `lasso_trace` (`stem`, `cycle`, `back_to`) in `--json`. `--no-trace` skips it. `violation.lasso` lengths now count distinct steps, leaving out stuttering steps the tableau product took
- Add `warpspec-syntax` (`syntax/`), a TLA+ lexer and parser ported from SANY's grammar. It accepts and rejects what SANY's parser does, including user-defined operators, precedence conflicts, indentation-sensitive `/\` and `\/` lists, proofs and unicode symbols, and parses the 681 modules of the repository, the TLA+ Examples, CommunityModules and the TLAPS library in about half a second. It is not yet used by the generator
- Add SANY's semantic pass to `warpspec-syntax`: `check_file` loads a spec's modules as SANY does (including modules written after the root module in the same file), resolves names, checks arity and levels, and reports SANY's semantic and level errors. `cargo xtask verify sany-parity` compares its verdicts and semantic graphs with SANY's on 825 modules; all verdicts agree, and every graph SANY can export matches

## [0.1.0] - 2026-12-01

- Add the `warpspec` command: `warpspec check Spec.tla [Spec.cfg]` generates the model, compiles it into a cached runner (`~/.cache/warpspec`) and checks it on an NVIDIA GPU or every CPU core, printing a TLC-style summary (and shortest counterexample trace on safety/deadlock violations) or, with `--json`, one JSON object. Its exit codes are TLC's: 0 for no error, 12 for a violated invariant or safety/action property, 13 for a violated liveness property, 11 for deadlock, 10 for a false assumption, 76 for an error evaluating an invariant and 75 for one computing a successor, and 1 when the check couldn't run. `warpspec gen` writes only the generated Rust
- Add shortest counterexample traces with decoded TLA+ states for invariant and deadlock violations (`--no-trace`, `--trace-limit N`), in both TLC text output and `--json`
- Add CPU liveness, `WF`/`SF` fairness, and initial/action `PROPERTY` checking via generalized Büchi automata over the explored state graph (pass `--skip-liveness` for safety only)
- Bundle `CommunityModules`, `TLCExt` and `Randomization` into `tla-gpu-gen`, removing the need for `--lib` on specs that extend them
- Each GitHub release ships `warpspec` and `tla-gpu-gen` for Linux x86_64 and arm64 (glibc 2.28 or newer) and Apple silicon, with SHA-256 checksums, an `install.sh` that installs them into `~/.local/bin` (`curl -LSfs https://github.com/praveenperera/warpspec/releases/latest/download/install.sh | sh`), and `cargo binstall` metadata
- Publish `warpspec` to npm: `npx warpspec check Spec.tla` or `npm install -g warpspec`. The `warpspec` package runs the binaries from `warpspec-linux-x64-gnu`, `warpspec-linux-arm64-gnu` or `warpspec-darwin-arm64`, which each hold the release's `warpspec` and `tla-gpu-gen`, and needs no install script
- Add the `skills/warpspec` agent skill for modelling a design in TLA+ and reading `warpspec check --json`
- Replace the 26 Python and shell maintenance scripts in `scripts/` with `cargo xtask` (including sharded parallel PTX compilation for GPU corpus verification)

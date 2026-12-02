# Changelog

## Unreleased

- Add an opt-in GPU liveness pass, `gen-gpu-bfs --liveness-engine coloring`, not yet verified on a GPU: the GPU records the state graph during the search and finds fair cycles by coloring-based strongly connected component decomposition. `gen-cpu-bfs --liveness-engine coloring` runs the same steps on CPU threads, and `--liveness-engine cross` runs them beside the CPU pass and fails unless both agree

## [0.1.0] - 2026-12-01

- Add the `warpspec` command: `warpspec check Spec.tla [Spec.cfg]` generates the model, compiles it into a cached runner (`~/.cache/warpspec`) and checks it on an NVIDIA GPU or every CPU core, printing a TLC-style summary (and shortest counterexample trace on safety/deadlock violations) or, with `--json`, one JSON object. Its exit codes are TLC's: 0 for no error, 12 for a violated invariant or safety/action property, 13 for a violated liveness property, 11 for deadlock, 10 for a false assumption, 76 for an error evaluating an invariant and 75 for one computing a successor, and 1 when the check couldn't run. `warpspec gen` writes only the generated Rust
- Add shortest counterexample traces with decoded TLA+ states for invariant and deadlock violations (`--no-trace`, `--trace-limit N`), in both TLC text output and `--json`
- Add CPU liveness, `WF`/`SF` fairness, and initial/action `PROPERTY` checking via generalized Büchi automata over the explored state graph (pass `--skip-liveness` for safety only)
- Bundle `CommunityModules`, `TLCExt` and `Randomization` into `tla-gpu-gen`, removing the need for `--lib` on specs that extend them
- Each GitHub release ships `warpspec` and `tla-gpu-gen` for Linux x86_64 and arm64 (glibc 2.28 or newer) and Apple silicon, with SHA-256 checksums, an `install.sh` that installs them into `~/.local/bin` (`curl -LSfs https://github.com/praveenperera/warpspec/releases/latest/download/install.sh | sh`), and `cargo binstall` metadata
- Publish `warpspec` to npm: `npx warpspec check Spec.tla` or `npm install -g warpspec`. The `warpspec` package runs the binaries from `warpspec-linux-x64-gnu`, `warpspec-linux-arm64-gnu` or `warpspec-darwin-arm64`, which each hold the release's `warpspec` and `tla-gpu-gen`, and needs no install script
- Add the `skills/warpspec` agent skill for modelling a design in TLA+ and reading `warpspec check --json`
- Replace the 26 Python and shell maintenance scripts in `scripts/` with `cargo xtask` (including sharded parallel PTX compilation for GPU corpus verification)

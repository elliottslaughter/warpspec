# Changelog

## Unreleased

- Add the `warpspec` command: `warpspec check Spec.tla [Spec.cfg]` generates the model, compiles it into a cached runner (`~/.cache/warpspec`) and checks it on an NVIDIA GPU or every CPU core, printing a TLC-style summary or, with `--json`, one JSON object. Its exit codes are TLC's: 0 for no error, 12 for a violated invariant or property, 11 for deadlock, 10 for a false assumption, 76 for an error evaluating an invariant and 75 for one computing a successor, and 1 when the check couldn't run. `warpspec gen` writes only the generated Rust
- Each GitHub release ships `warpspec` and `tla-gpu-gen` for Linux x86_64 and arm64 (glibc 2.28 or newer) and Apple silicon, with SHA-256 checksums, an `install.sh` that installs them into `~/.local/bin` (`curl -LSfs https://github.com/praveenperera/tla-gpu-model-checker/releases/latest/download/install.sh | sh`), and `cargo binstall` metadata
- Publish `warpspec` to npm: `npx warpspec check Spec.tla` or `npm install -g warpspec`. The `warpspec` package runs the binaries from `warpspec-linux-x64-gnu`, `warpspec-linux-arm64-gnu` or `warpspec-darwin-arm64`, which each hold the release's `warpspec` and `tla-gpu-gen`, and needs no install script
- Add the `skills/warpspec` agent skill for modelling a design in TLA+ and reading `warpspec check --json`

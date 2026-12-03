# warpspec

Explicit-state model checking for TLA+ on an NVIDIA GPU or every CPU core. `warpspec check` compiles a spec and its TLC config to native code, explores every reachable state and reports TLC's distinct, generated and depth counts with TLC's exit codes.

```bash
npx warpspec check Spec.tla            # the cfg defaults to Spec.cfg beside it
npx warpspec check Spec.tla --json     # one JSON object, for scripts and coding agents
npm install -g warpspec                # or install the command
```

A CPU check compiles the spec in-process and needs no other tools. A spec with liveness `PROPERTIES` is checked by a runner compiled with `cargo`, so it needs a Rust toolchain (1.88 or newer, from [rustup.rs](https://rustup.rs)) and a C compiler (the Visual Studio C++ build tools on Windows), as do a CUDA check's counterexample traces and checks through cuda-oxide. The packages cover Linux x64 and arm64 with glibc 2.28 or newer, macOS on Apple silicon and Intel, and Windows x64, where checks run on the CPU. Elsewhere, build from source with `cargo install --locked --git https://github.com/praveenperera/warpspec warpspec tla-gpu-gen`.

Exit codes: 0 no error, 12 a violated invariant or safety/action property, 13 a violated liveness property, 11 deadlock, 10 a false assumption, 76 an error evaluating an invariant, 75 one computing a successor, and 1 when the check couldn't run.

The [repository](https://github.com/praveenperera/warpspec) has the full documentation and an agent skill for writing and checking specs.

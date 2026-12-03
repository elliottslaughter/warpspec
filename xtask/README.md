# xtask

The repository's build, generation and verification tasks, run from the repo root as
`cargo xtask <group> <task>` (`cargo xtask --help` lists every flag). Each flag that
replaced an environment variable of the old scripts still reads that variable.

| Old script | Command |
| --- | --- |
| `scripts/env.sh` | `eval "$(cargo xtask build env)"`; `--check` reports missing toolchain pieces |
| `scripts/install-oxide.sh` | `cargo xtask build install-oxide` |
| `scripts/oxide-setup.sh` | `cargo xtask build oxide-setup` |
| `scripts/build-ptx.sh [ARCH]` | `cargo xtask build ptx [ARCH]` |
| `scripts/build-gpu.sh` | `cargo xtask build gpu` |
| `scripts/gen_models.sh` | `cargo xtask gen models` (`--check` diffs against `model/gen` instead of writing) |
| `scripts/gen_sweep.py` | `cargo xtask gen sweep` |
| `scripts/sweep_check.py` | `cargo xtask verify sweep-check` (`SWEEP_*` variables or `--cfgs`, `--jobs`, ...) |
| `scripts/trace_check.py` | `cargo xtask verify traces` (`TRACE_CFGS`, `TRACE_TSV`) |
| `scripts/compact_check.py` | `cargo xtask verify compact [--gpu] [--wide] [--load L] HOST MODEL[:SLOTS[:FRONTIER]]...` |
| `scripts/gpu_verify.py build` | `cargo xtask verify gpu-build` |
| `scripts/gpu_verify.py run` | `./xtask verify gpu-run` inside the unpacked bundle |
| `modal run scripts/gpu_verify_modal.py` | `cargo xtask verify gpu-modal` (the Modal entrypoint stays in Python) |
| `scripts/gpu-run.sh TAG [PHASES]` | `cargo xtask verify gpu-suite TAG [PHASES]` |
| `scripts/tlc.sh` | `cargo xtask tlc run` |
| `scripts/tlc_bench.sh` | `cargo xtask tlc bench` |
| `scripts/tlc_profile.sh` | `cargo xtask tlc profile` (runs `scripts/JfrSplit.java`) |
| `scripts/tlc_examples_oracle.py` | `cargo xtask tlc examples-oracle` |
| `scripts/tlc_oracle_missing.sh` | `cargo xtask tlc oracle-missing` |
| `scripts/pc_r3_oracles.sh` | `cargo xtask tlc pc-r3-oracles` |
| `scripts/cpu_bench.sh` | `cargo xtask bench cpu` |
| `scripts/gen_cpu_suite.sh` | `cargo xtask bench gen-cpu-suite` |
| `scripts/lm_cpu_suite.sh` | `cargo xtask bench lm-cpu-suite` |
| `scripts/size_cpu_arm.sh` | `cargo xtask bench size-cpu-arm` |
| `scripts/tlamc_bench.sh` | `cargo xtask bench tlamc` |
| `scripts/scan_features.py` | `cargo xtask scan-features examples\|industrial` |
| `scripts/cpu-submit.sh` | `cargo xtask submit cpu` |
| `scripts/gpu-submit.sh` | `cargo xtask submit gpu` |

## The sharded GPU verification bundle

`verify gpu-build` packs the corpus models that passed on the CPU first-fit-decreasing
into PTX shards of at most `--shard-max-bytes` (4 MB) of generated Rust, so no single
cargo-oxide build stalls on one huge LLVM module, and builds `--jobs` (4) shards at a time
beside the base PTX and the host binary. A shard compiles only its own models' seed,
expand, filter and insert kernels (the kernels crate without `builtin-models`, its models in
`src/models.rs`); the base PTX holds the hand-written kernels and `model/gen`. `--max-bytes` (`GPU_VERIFY_MAX_BYTES`, default
1000000, or `unlimited`) skips the largest models; a model larger than a shard still builds
alone, and the largest generated models (10 MB and up) take hours in LLVM by themselves.

The bundle holds the host, `ptx/verify_shard_<k>.ptx`, `expected.tsv` (with each model's
shard), `shards.tsv`, the source tree and this xtask binary, so the GPU box needs no Rust
toolchain: `gpu-run` loads each model's shard through the host's `TLAGPU_PTX` variable,
then runs the suite's gencheck, kvs, sym and genpc phases on the embedded base PTX.

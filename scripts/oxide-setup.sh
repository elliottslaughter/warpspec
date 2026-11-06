#!/usr/bin/env bash
# Builds cargo-oxide's codegen backend into the project CARGO_HOME (tool setup, no kernels)
set -euo pipefail
source "$(dirname "$0")/env.sh"
cd "$TLAGPU_ROOT/kernels"
cargo "+$TLAGPU_TOOLCHAIN" oxide setup 2>&1 | tail -15
ls "$CARGO_HOME/cuda-oxide" 2>/dev/null | head

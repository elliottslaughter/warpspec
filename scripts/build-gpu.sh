#!/usr/bin/env bash
# Builds the PTX (scripts/build-ptx.sh) and the GPU host binary. CPU only, so it runs as
# a homebased task before the GPU job, never inside one, where it would hold the GPU
# for minutes without using it
#   homebased task run --name "tla-gpu build" -- scripts/build-gpu.sh
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
"$here/scripts/build-ptx.sh" sm_120
(cd "$here/host" && CARGO_TARGET_DIR=$HOME/.cache/tla-gpu/target-host-gpu cargo build --release --features gpu 2>&1 | tail -3)

#!/usr/bin/env bash
# Builds kernels/ to PTX with cargo-oxide at the pinned cuda-rust commit and writes
# kernels/ptx/tla_gpu.sm_120.ptx plus ptxas -v stats and the tool versions. Runs through
# the GPU queue (scripts/gpu-job.sh build-ptx scripts/build-ptx.sh)
set -euo pipefail
source "$(dirname "$0")/env.sh"
arch=${1:-sm_120}
crate=$TLAGPU_ROOT/kernels
out=$crate/ptx
mkdir -p "$out" "$TLAGPU_TARGET"
[[ "$(cat "$CARGO_HOME/cargo-oxide.rev" 2>/dev/null)" == "$TLAGPU_OXIDE_REPO $TLAGPU_OXIDE_REV" ]] || { echo "cargo-oxide not at the pin; run scripts/install-oxide.sh" >&2; exit 1; }

# the toolchain's own llc, so a stray llc-21 on PATH can't change codegen
host=$(rustc "+$TLAGPU_TOOLCHAIN" -vV | sed -n 's/^host: //p')
llc=$(rustc "+$TLAGPU_TOOLCHAIN" --print sysroot)/lib/rustlib/$host/bin/llc
[[ -x $llc ]] || { echo "no llc at $llc; rustup component add llvm-tools --toolchain $TLAGPU_TOOLCHAIN" >&2; exit 1; }
export CUDA_OXIDE_LLC=$llc
export CUDA_OXIDE_OPT=${llc%llc}opt
export CUDA_OXIDE_LLVM_LINK=${llc%llc}llvm-link

cd "$crate"
# cargo-oxide only writes PTX when the crate itself recompiles
cargo "+$TLAGPU_TOOLCHAIN" clean -q --target-dir "$TLAGPU_TARGET/$arch" -p tla-gpu-kernels 2>/dev/null || true
tmp=$(mktemp -d)
CARGO_TARGET_DIR=$TLAGPU_TARGET/$arch CUDA_OXIDE_PTX_DIR=$tmp cargo "+$TLAGPU_TOOLCHAIN" oxide build --arch "$arch" 2>&1 | tail -30
ptx=$(ls "$tmp"/*.ptx | head -1)
cp "$ptx" "$out/tla_gpu.$arch.ptx"
rm -rf "$tmp"

if grep -qE '^\s*call' "$out/tla_gpu.$arch.ptx"; then
  echo "PTX has a call:" >&2
  grep -nE '^\s*call' "$out/tla_gpu.$arch.ptx" | head >&2
  exit 1
fi

ptxas -arch="$arch" -v -o /dev/null "$out/tla_gpu.$arch.ptx" > "$out/ptxas.$arch.txt" 2>&1
cat "$out/ptxas.$arch.txt"
{
  echo "cuda-rust $TLAGPU_OXIDE_REV"
  rustc "+$TLAGPU_TOOLCHAIN" -V
  "$llc" --version | head -2
  ptxas --version | tail -1
} > "$out/tools.txt"
grep -m1 '^\.version' "$out/tla_gpu.$arch.ptx"

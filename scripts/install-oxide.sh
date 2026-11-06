#!/usr/bin/env bash
# Installs cargo-oxide at the pinned cuda-rust commit under the project CARGO_HOME
set -euo pipefail
source "$(dirname "$0")/env.sh"
mkdir -p "$CARGO_HOME"
# rustup and its toolchains stay shared with ~/.cargo
export RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}
stamp=$CARGO_HOME/cargo-oxide.rev
if [[ "$(cat "$stamp" 2>/dev/null)" != "$TLAGPU_OXIDE_REPO $TLAGPU_OXIDE_REV" ]]; then
  rustup component add rust-src rustc-dev llvm-tools --toolchain "$TLAGPU_TOOLCHAIN"
  "$HOME/.cargo/bin/cargo" "+$TLAGPU_TOOLCHAIN" install --locked --force --git "$TLAGPU_OXIDE_REPO" --rev "$TLAGPU_OXIDE_REV" cargo-oxide
  echo "$TLAGPU_OXIDE_REPO $TLAGPU_OXIDE_REV" > "$stamp"
fi
ls -la "$CARGO_HOME/bin"

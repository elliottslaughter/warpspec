#!/bin/sh
# Installs warpspec and tla-gpu-gen from the latest GitHub release, or builds them with cargo
# when no release matches this platform
#
#   curl -fsSL https://raw.githubusercontent.com/praveenperera/tla-gpu-model-checker/master/scripts/install.sh | sh
#   sh install.sh [--version v0.1.0] [--dir ~/.local/bin] [--skill-dir ~/.claude/skills] [--from-source]
#
# WARPSPEC_INSTALL_DIR sets the default --dir. warpspec compiles every spec with cargo, so it
# needs Rust 1.88 or newer at run time either way
set -eu

repo=praveenperera/tla-gpu-model-checker
version=latest
dir=${WARPSPEC_INSTALL_DIR:-$HOME/.local/bin}
skill_dir=
from_source=0

while [ $# -gt 0 ]; do
  case $1 in
    --version) version=$2; shift 2 ;;
    --dir) dir=$2; shift 2 ;;
    --skill-dir) skill_dir=$2; shift 2 ;;
    --from-source) from_source=1; shift ;;
    -h|--help) sed -n '2,10p' "$0"; exit 0 ;;
    *) echo "install.sh: unknown argument $1" >&2; exit 1 ;;
  esac
done

say() { printf 'warpspec install: %s\n' "$*" >&2; }
die() { say "$*"; exit 1; }

target=
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) target=x86_64-unknown-linux-gnu ;;
  Linux-aarch64|Linux-arm64) target=aarch64-unknown-linux-gnu ;;
  Darwin-arm64) target=aarch64-apple-darwin ;;
esac

if ! command -v cargo >/dev/null 2>&1; then
  say "cargo not found: warpspec compiles each spec with it, so install Rust first (https://rustup.rs)"
  [ "$from_source" = 1 ] && exit 1
fi

mkdir -p "$dir"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT INT TERM

if [ "$from_source" = 0 ] && [ -n "$target" ]; then
  asset=warpspec-$target.tar.gz
  if [ "$version" = latest ]; then
    url=https://github.com/$repo/releases/latest/download/$asset
  else
    url=https://github.com/$repo/releases/download/$version/$asset
  fi
  say "downloading $url"
  if curl -fsSL "$url" -o "$tmp/$asset" && curl -fsSL "$url.sha256" -o "$tmp/$asset.sha256"; then
    want=$(cut -d' ' -f1 "$tmp/$asset.sha256")
    if command -v sha256sum >/dev/null 2>&1; then
      got=$(sha256sum "$tmp/$asset" | cut -d' ' -f1)
    else
      got=$(shasum -a 256 "$tmp/$asset" | cut -d' ' -f1)
    fi
    [ "$want" = "$got" ] || die "checksum mismatch for $asset: expected $want, got $got"
    tar -xzf "$tmp/$asset" -C "$tmp"
    src=$tmp/warpspec-$target
    install -m 755 "$src/warpspec" "$src/tla-gpu-gen" "$dir/"
    skills_src=$src/skills
  else
    say "no release asset for $target ($version); building from source"
    from_source=1
  fi
else
  from_source=1
fi

if [ "$from_source" = 1 ]; then
  command -v cargo >/dev/null 2>&1 || die "building from source needs cargo (https://rustup.rs)"
  rev_args=
  [ "$version" != latest ] && rev_args="--tag $version"
  # shellcheck disable=SC2086
  cargo install --locked --root "$tmp/root" --git "https://github.com/$repo" $rev_args warpspec tla-gpu-gen
  install -m 755 "$tmp/root/bin/warpspec" "$tmp/root/bin/tla-gpu-gen" "$dir/"
  git clone -q --depth 1 ${rev_args:+--branch "$version"} "https://github.com/$repo" "$tmp/src" 2>/dev/null || true
  skills_src=$tmp/src/skills
fi

if [ -n "$skill_dir" ]; then
  [ -d "$skills_src/warpspec" ] || die "the agent skill is missing from the download"
  mkdir -p "$skill_dir"
  rm -rf "$skill_dir/warpspec"
  cp -R "$skills_src/warpspec" "$skill_dir/warpspec"
  say "installed the agent skill to $skill_dir/warpspec"
fi

say "installed warpspec and tla-gpu-gen to $dir"
case ":$PATH:" in
  *":$dir:"*) ;;
  *) say "add $dir to PATH, e.g. export PATH=\"$dir:\$PATH\"" ;;
esac
"$dir/warpspec" --version

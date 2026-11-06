#!/usr/bin/env bash
# Runs the hand-compiled CPU checker and keeps its JSON; usage: cpu_bench.sh <tag> <args...>
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
tag=$1; shift
mkdir -p "$here/results/cpu"
uptime
"$HOME/.cache/tla-gpu/target-host/release/tla-gpu-host" cpu-bfs "$@" | tee "$here/results/cpu/$tag.json"

#!/usr/bin/env bash
# Runs the hand-compiled CPU checker and keeps its JSON; usage: cpu_bench.sh <tag> <args...>
# CPU_CMD picks the subcommand: cpu-bfs (EWD998, default) or lm-cpu-bfs (LamportMutex)
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
tag=$1; shift
mkdir -p "$here/results/cpu"
uptime
"$HOME/.cache/tla-gpu/target-host/release/tla-gpu-host" "${CPU_CMD:-cpu-bfs}" "$@" | tee "$here/results/cpu/$tag.json"

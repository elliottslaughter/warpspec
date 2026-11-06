#!/usr/bin/env bash
# Time one TLC run and keep its log; usage: tlc_bench.sh <workers> <spec.tla> <cfg> <tag> [extra TLC args]
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
workers=$1; spec=$2; cfg=$3; tag=$4; shift 4
mkdir -p "$here/results/tlc"
log="$here/results/tlc/$tag.log"
{ echo "host=$(hostname) date=$(TZ=America/Chicago date '+%F %T %Z') workers=$workers cfg=$cfg"; uptime; } > "$log"
start=$(date +%s.%N); "$here/scripts/tlc.sh" "$workers" "$here/$spec" "$cfg" "$@" 2>&1 | grep -v "^Progress\|^Checkpointing\|Semantic processing\|Linting of\|Parsing file" | tee -a "$log"
echo "wall_s=$(python3 -c "import time;print(round(time.time()-$start,1))")" | tee -a "$log"

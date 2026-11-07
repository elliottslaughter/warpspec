#!/usr/bin/env bash
# Interim size test, CPU arm: waits for an idle box (1-minute load under 2, at least 25 GB
# available), then runs the generated CPU checker on the compact set inside a systemd scope
# capped at 20 GiB, once per round, and records each run's JSON and the scope's peak memory
#   scripts/size_cpu_arm.sh <tag> <model> <buckets> <level slots> [rounds] [threads]
# Results go to results/cpu/<tag>/. Run it as a homebased task: the wait can take hours
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
tag=$1; model=$2; nb=$3; slots=$4; rounds=${5:-2}; threads=${6:-24}
host=${HOST_BIN:-$HOME/.cache/tla-gpu/target-compact/release/tla-gpu-host}
out=$here/results/cpu/$tag
mkdir -p "$out"

idle() {
  local load avail
  load=$(cut -d' ' -f1 /proc/loadavg)
  avail=$(free -g | awk '/^Mem:/{print $7}')
  python3 -c "import sys; sys.exit(0 if float(sys.argv[1]) < 2 and int(sys.argv[2]) >= 25 else 1)" "$load" "$avail"
}

for r in $(seq "$rounds"); do
  until idle; do sleep 60; done
  echo "round $r start $(TZ=America/Chicago date '+%F %H:%M %Z') loadavg $(cut -d' ' -f1-3 /proc/loadavg) available $(free -g | awk '/^Mem:/{print $7}') GB"
  # the scope's own cgroup reports its peak, which covers every allocation of the run
  systemd-run --user --scope -p MemoryMax=20G -q bash -c '
    "$0" gen-cpu-bfs --model "$1" --compact "$2" --slots "$3" --threads "$4" > "$5.json" 2> "$5.err"; s=$?
    cat "/sys/fs/cgroup$(cut -d: -f3 /proc/self/cgroup)/memory.peak" > "$5.peak"
    exit $s' "$host" "$model" "$nb" "$slots" "$threads" "$out/$model-r$r" || { echo "round $r failed:"; tail -3 "$out/$model-r$r.err"; exit 1; }
  python3 -c "
import json, sys
d = json.load(open(sys.argv[1] + '.json')); c = d['extra']['compact']
peak = int(open(sys.argv[1] + '.peak').read()) / 2**30
print(sys.argv[2], 'r' + sys.argv[3], d['distinct'], d['generated_all'], d['depth'], round(d['seconds'], 2), 's', round(d['distinct'] / d['seconds'] / 1e6, 1), 'M states/s', round(c['bytes_per_state'], 2), 'B/state', round(peak, 2), 'GiB peak')
" "$out/$model-r$r" "$model" "$r"
  echo "round $r end loadavg $(cut -d' ' -f1-3 /proc/loadavg)"
done

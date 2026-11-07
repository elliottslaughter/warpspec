#!/usr/bin/env bash
# CPU arms of the compiler gate on 24 threads: hand-compiled against generated models on
# EWD998 N4 and LamportMutex N4 c5 (mask loop and inline), then the PaxosCommit models,
# two rounds each in ABBA order. Waits for an idle box first; writes results/cpu/gen-*.json
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
bin=$HOME/.cache/tla-gpu/target-host/release/tla-gpu-host
out=$here/results/cpu
mkdir -p "$out"
# timing needs an idle box: wait up to 2 h for the 1-minute load to drop below 2
for _ in $(seq 720); do
  awk '{exit !($1 < 2)}' /proc/loadavg && break
  sleep 10
done
t() { python3 -c "import json,sys;d=json.load(sys.stdin);print(round(d['seconds'],3),d['distinct'],d['generated_all'],d['depth'])"; }
run() {
  local tag=$1; shift
  echo "load $(cut -d' ' -f1 /proc/loadavg) $tag $("$bin" "$@" --threads 24 | tee "$out/gen-$tag.json" | t)"
}
for r in 1 2; do
  run ewd-hand-r$r-a cpu-bfs --n 4 --slots $((1<<29))
  run ewd-gen-r$r-a gen-cpu-bfs --model ewd998_n4 --slots $((1<<29))
  run ewd-geninline-r$r gen-cpu-bfs --model ewd998_n4 --slots $((1<<29)) --inline
  run ewd-gen-r$r-b gen-cpu-bfs --model ewd998_n4 --slots $((1<<29))
  run ewd-hand-r$r-b cpu-bfs --n 4 --slots $((1<<29))
done
for r in 1 2; do
  run lm-hand-r$r-a lm-cpu-bfs --n 4 --max-clock 5 --slots $((1<<30))
  run lm-gen-r$r-a gen-cpu-bfs --model lm_n4c5 --slots $((1<<30))
  run lm-handinline-r$r lm-cpu-bfs --n 4 --max-clock 5 --slots $((1<<30)) --inline
  run lm-geninline-r$r gen-cpu-bfs --model lm_n4c5 --slots $((1<<30)) --inline
  run lm-gen-r$r-b gen-cpu-bfs --model lm_n4c5 --slots $((1<<30))
  run lm-hand-r$r-b lm-cpu-bfs --n 4 --max-clock 5 --slots $((1<<30))
done
for r in 1 2; do
  run pc_a4-r$r gen-cpu-bfs --model pc_a4 --slots $((1<<27))
  run pc_a4-inline-r$r gen-cpu-bfs --model pc_a4 --slots $((1<<27)) --inline
  run pc_r3-r$r gen-cpu-bfs --model pc_r3 --slots 1800000000
  run pc_r3-inline-r$r gen-cpu-bfs --model pc_r3 --slots 1800000000 --inline
done

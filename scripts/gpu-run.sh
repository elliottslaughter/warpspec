#!/usr/bin/env bash
# One GPU-queue job: build the PTX and the host, check N=3 against TLC (plus
# compute-sanitizer), time N=4, then the fingerprint-capacity benchmark
#   scripts/gpu-run.sh <tag> [phases: build,check,bench,fp]
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
tag=$1; phases=${2:-build,check,bench,fp}
out=$here/results/gpu/$tag
mkdir -p "$out"
nvidia-smi --query-gpu=name,driver_version,memory.used,memory.total,utilization.gpu,clocks.sm,clocks.mem --format=csv | tee "$out/nvidia-smi.txt"
bin=$HOME/.cache/tla-gpu/target-host-gpu/release/tla-gpu-host
has() { [[ ",$phases," == *",$1,"* ]]; }

if has build; then
  "$here/scripts/build-ptx.sh" sm_120 | tee "$out/build-ptx.txt"
  (cd "$here/host" && CARGO_TARGET_DIR=$HOME/.cache/tla-gpu/target-host-gpu cargo build --release --features gpu 2>&1 | tail -3)
fi

if has check; then
  "$bin" gpu-bfs --n 3 --slots $((1<<23)) --frontier $((1<<22)) | tee "$out/n3.json"
  compute-sanitizer --tool memcheck --error-exitcode 9 "$bin" gpu-bfs --n 3 --slots $((1<<23)) --frontier $((1<<22)) > "$out/n3-memcheck.txt" 2>&1 \
    && echo "memcheck clean" || { echo "memcheck failed"; tail -30 "$out/n3-memcheck.txt"; exit 1; }
  tail -3 "$out/n3-memcheck.txt"
fi

if has bench; then
  "$bin" gpu-bfs --n 4 --levels > "$out/n4-levels.json" 2> "$out/n4-levels.txt"
  for r in 1 2 3; do "$bin" gpu-bfs --n 4 | tee "$out/n4-run$r.json"; done
fi

if has size; then
  # larger configs: how many states, and do they fit in one card
  for cfg in "4 4 4 12" "4 4 3 9" "4 3 4 12" "5 3 3 9"; do
    set -- $cfg
    "$bin" gpu-bfs --n $1 --cmax $2 --pmax $3 --qmax $4 --slots 3200000000 --frontier $((1<<27)) \
      > "$out/size-n$1-c$2-p$3-q$4.json" 2> "$out/size-n$1-c$2-p$3-q$4.err" || true
    echo "n=$1 cmax=$2 pmax=$3 qmax=$4: $(cat "$out/size-n$1-c$2-p$3-q$4.json") $(tail -1 "$out/size-n$1-c$2-p$3-q$4.err")"
  done
fi

if has n5; then
  # N=5: how far one card gets before the table or a frontier level overflows
  "$bin" gpu-bfs --n 5 --slots 2900000000 --frontier $((1<<28)) --levels > "$out/n5.json" 2> "$out/n5-levels.txt" || true
  cat "$out/n5.json"; grep "^level" "$out/n5-levels.txt" | tail -4; grep -m1 "checker error\|overflow" "$out/n5-levels.txt" || true
fi

if has ncu; then
  # the widest levels (16-18) of N=4; launch 0 is the seed kernel
  ncu --clock-control none --kernel-name ewd998_expand --launch-skip 16 --launch-count 1 \
    --section SpeedOfLight --section MemoryWorkloadAnalysis --section Occupancy --section WarpStateStats \
    "$bin" gpu-bfs --n 4 > "$out/ncu-n4-level17.txt" 2>&1 || true
  grep -E "Throughput|Duration|Achieved Occupancy|Hit Rate|Stall|Memory \[%\]|DRAM" "$out/ncu-n4-level17.txt" | head -40
fi

if has fp; then
  "$bin" fp-bench --slots $((1<<31)) --batch $((1<<27)) --max-load 0.92 | tee "$out/fp-16gb.json"
  "$bin" fp-bench --slots 3500000000 --batch $((1<<28)) --max-load 0.92 | tee "$out/fp-28gb.json"
fi

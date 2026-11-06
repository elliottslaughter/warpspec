#!/usr/bin/env bash
# Builds tla-mc (third_party/tla-mc) once, then times one compiled run
# usage: tlamc_bench.sh <workers> <spec.tla> <cfg> <tag>
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
workers=$1; spec=$2; cfg=$3; tag=$4
export CARGO_TARGET_DIR=$HOME/.cache/tla-gpu/target-tlamc
bin=$CARGO_TARGET_DIR/release/tla-mc
[[ -x $bin ]] || (cd "$here/third_party/tla-mc" && cargo build --release --locked)
mkdir -p "$here/results/tlamc"
log=$here/results/tlamc/$tag.log
cd "$(dirname "$here/$spec")"
{ echo "date=$(TZ=America/Chicago date '+%F %T %Z') workers=$workers cfg=$cfg rev=$(git -C "$here/third_party/tla-mc" rev-parse HEAD)"; uptime; } > "$log"
# the compile step is timed apart from the check: a first run builds and caches the checker
start=$(date +%s.%N)
"$bin" ${TLAMC_MODE--compile} -workers "$workers" -lib "$here/third_party/CommunityModules/modules" -metadir /var/tmp/tlamc-$tag -config "$cfg" "$(basename "$spec")" 2>&1 | tee -a "$log"
echo "wall_s=$(python3 -c "import time;print(round(time.time()-$start,1))")" | tee -a "$log"

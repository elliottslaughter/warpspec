#!/bin/bash
# ab.sh NAME MODEL_DIR VARS OUT [ROUNDS]: normal (bin-r3b) then sweep (bin-sweep), back to back, 16 threads, perf on
S=/tmp/claude-1004/-scratch-eslaught-realm/1cccc3eb-fc32-4c1f-a02d-70ec77af438a/scratchpad
T=/scratch/eslaught/realm/warpspec-work-log/tools
N=$1; M=$2; V=$3; OUT=$4; R=${5:-1}
export CUDA_VISIBLE_DEVICES= TMPDIR=/scr-ssd/eslaught/sweep-tmp
mkdir -p $TMPDIR
for r in $(seq $R); do
  echo "== $N round $r normal $(date +%T)"
  timeout 7200 $T/run_direct.sh $S/bin-r3b/warpspec $M $OUT/normal-$r --threads 16
  echo "== $N round $r sweep $(date +%T)"
  timeout 7200 $S/sweep/run_sweep.sh ${SWEEPBIN:-$S/bin-sweep} $M $OUT/sweep-$r ab-$N-$r "$V" --threads 16
  echo "== $N round $r done $(date +%T)"
done
rm -rf $TMPDIR

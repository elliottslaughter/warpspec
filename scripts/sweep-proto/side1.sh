#!/bin/bash
# side1.sh: 2-thread side runs beside MCNotifyBig: bin-sweep2 validation (CHECK_EVERY=1) on small configs, then an MCAncestor instruction A/B
S=/tmp/claude-1004/-scratch-eslaught-realm/1cccc3eb-fc32-4c1f-a02d-70ec77af438a/scratchpad
T=/scratch/eslaught/realm/warpspec-work-log/tools
. $S/sweep/vars.sh
export CUDA_VISIBLE_DEVICES=
grep -v '^done' $S/sweep/models/dirs.txt | while read m c dir; do
  case $m in MCNotify|MCReadmit) continue;; esac
  O=$S/sweep/runs/suite2/$m-$c
  WS_SWEEP_CHECK_EVERY=1 PERF=0 timeout 1800 $S/sweep/run_sweep.sh $S/bin-sweep2 $dir $O suite2-$m-$c "$(vars_of $m)" --threads 2 --no-trace
  python3 $S/sweep/compare.py $O $S/sweep-r3/runs/$m-$c/out.json "$m-$c"
done > $S/sweep/runs/suite2.txt 2>&1
M=$S/sweep/cache/models/4a79a8702892a5b295c2
O=$S/sweep/runs/anc-ab2
timeout 3600 $T/run_direct.sh $S/bin-r3b/warpspec $M $O/normal-1 --threads 2
timeout 3600 $S/sweep/run_sweep.sh $S/bin-sweep $M $O/sweepnaive-1 ab2n "$AV" --threads 2
timeout 3600 $S/sweep/run_sweep.sh $S/bin-sweep2 $M $O/sweepdelta-1 ab2d "$AV" --threads 2
echo done > $S/sweep/runs/side1.done

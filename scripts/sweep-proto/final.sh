#!/bin/bash
S=/tmp/claude-1004/-scratch-eslaught-realm/1cccc3eb-fc32-4c1f-a02d-70ec77af438a/scratchpad; . $S/sweep/vars.sh
export SWEEPBIN=$S/bin-sweep2
$S/sweep/ab.sh deepswitch /tmp/claude-1004/-scratch-eslaught-realm/1cccc3eb-fc32-4c1f-a02d-70ec77af438a/scratchpad/sweep/cache/models/51503dc417f756f04a16 "$AV" $S/sweep/runs/ab-deep2 1
$S/sweep/ab.sh notify $S/sweep/cache/models/5838aa5e45701ee1e7ee "$NV" $S/sweep/runs/ab-notify3 1
export CUDA_VISIBLE_DEVICES= TMPDIR=/scr-ssd/eslaught/sweep-tmp; mkdir -p $TMPDIR
while read m c dir; do O=$S/sweep/runs/viol2/$m-$c; WS_SWEEP_CHECK_EVERY=1 PERF=0 timeout 600 $S/sweep/run_sweep.sh $S/bin-sweep2 $dir $O viol2-$m-$c "$(vars_of $m)" --threads 16 --no-trace; echo "$m $c: $(grep SWEEP_ERROR $O/stderr | tr '\n' ' ') $(grep SWEEP_VIOLATION $O/stderr)"; done < $S/sweep/models/viol-dirs.txt > $S/sweep/runs/viol2.txt
rm -rf $TMPDIR
echo done > $S/sweep/runs/final.done

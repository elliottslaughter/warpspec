#!/bin/bash
# suite.sh BIN TAG [THREADS]: the sweep on every model in models/dirs.txt but MCNotify, compared with sweep-r3
S=/tmp/claude-1004/-scratch-eslaught-realm/1cccc3eb-fc32-4c1f-a02d-70ec77af438a/scratchpad
. $S/sweep/vars.sh
B=$1; TAG=$2; TH=${3:-16}
grep -v '^done' $S/sweep/models/dirs.txt | while read m c dir; do
  [ "$m" = MCNotify ] && continue
  [ -z "$dir" ] && { echo "$m $c NO MODEL"; continue; }
  O=$S/sweep/runs/$TAG/$m-$c
  ce=1; [ "$m" = MCReadmit ] && ce=256
  WS_SWEEP_CHECK_EVERY=$ce timeout 1800 $S/sweep/run_sweep.sh $B $dir $O $TAG-$m-$c "$(vars_of $m)" --threads $TH --no-trace
  python3 $S/sweep/compare.py $O $S/sweep-r3/runs/$m-$c/out.json "$m-$c"
done

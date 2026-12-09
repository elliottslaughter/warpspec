#!/bin/bash
# big.sh: the exploratory MCNotifyBig sweep, 14 threads (2 left for side runs), up to ~8 h, RSS cap 108G (watchdog 120G),
# bucket cap 140G on /scr-ssd
S=/tmp/claude-1004/-scratch-eslaught-realm/1cccc3eb-fc32-4c1f-a02d-70ec77af438a/scratchpad
. $S/sweep/vars.sh
M=$(awk '{print $3}' $S/sweep/models/big.txt)
OUT=$S/sweep/runs/big
mkdir -p $OUT
export WS_SWEEP_RSS_CAP=108G WS_SWEEP_DISK_CAP=140G WS_SWEEP_SECS=28200
( sleep 2; tail -n +1 -F $OUT/stderr 2>/dev/null | while IFS= read -r l; do echo "$(date +%T) $l"; done > $OUT/stamped.log ) &
L=$!
timeout -s TERM 29400 $S/sweep/run_sweep.sh $S/bin-sweep $M $OUT big "$NV" --threads 14
echo "exit $? $(date '+%F %T')" >> $OUT/meta
sleep 5; kill $L 2>/dev/null; pkill -f "tail -n +1 -F $OUT/stderr" 2>/dev/null
echo done > $OUT/finished

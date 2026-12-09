#!/bin/bash
# run_sweep.sh BIN MODEL_DIR OUT RUNNAME VARS [runner flags...]: one sweep run (WS_SWEEP=1), its
# buckets under /scr-ssd/eslaught/sweep-RUNNAME; other WS_SWEEP_* settings pass through the env
T=/scratch/eslaught/realm/warpspec-work-log/tools
B=$1; M=$2; OUT=$3; RUN=$4; VARS=$5; shift 5
export CUDA_VISIBLE_DEVICES= WS_SWEEP=1 WS_SWEEP_VARS="$VARS" WS_SWEEP_DIR=/scr-ssd/eslaught/sweep-$RUN
[ "${SWEEP_NOSORT:-0}" = 1 ] || export WS_SWEEP_SORT=1
export WS_SWEEP_DESC=$(ls "$M"/zero/*/model.json | head -1)
mkdir -p /scr-ssd/eslaught
DISK=/scr-ssd $T/run_direct.sh $B/warpspec $M $OUT "$@"
rc=$?
rm -rf /scr-ssd/eslaught/sweep-$RUN
exit $rc

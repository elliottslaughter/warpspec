#!/bin/bash
S=/tmp/claude-1004/-scratch-eslaught-realm/1cccc3eb-fc32-4c1f-a02d-70ec77af438a/scratchpad; T=/scratch/eslaught/realm/warpspec-work-log/tools
export CUDA_VISIBLE_DEVICES=
timeout 21600 $S/sweep/run_sweep.sh $S/bin-sweep2 /tmp/claude-1004/-scratch-eslaught-realm/1cccc3eb-fc32-4c1f-a02d-70ec77af438a/scratchpad/sweep/cache/models/51503dc417f756f04a16 $S/sweep/runs/deep-2t/sweepdelta-1 deep2t "localTotal,reportedUp,childAcc,flushing,myEpoch,invalEpoch,ownerAcc,watermark,triggered,appliedTs,tsSent,tsAcc,-unaltered" --threads 2
timeout 14400 $T/run_direct.sh $S/bin-r3b/warpspec /tmp/claude-1004/-scratch-eslaught-realm/1cccc3eb-fc32-4c1f-a02d-70ec77af438a/scratchpad/sweep/cache/models/51503dc417f756f04a16 $S/sweep/runs/deep-2t/normal-1 --threads 2
echo done > $S/sweep/runs/side2.done

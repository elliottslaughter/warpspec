#!/bin/bash
# build_model.sh BIN SPECDIR MODEL CFG OUTPREFIX: builds the model into $S/sweep/cache and prints its cache dir
S=/tmp/claude-1004/-scratch-eslaught-realm/1cccc3eb-fc32-4c1f-a02d-70ec77af438a/scratchpad
B=$1; SP=$2; M=$3; C=$4; O=$5
export CUDA_VISIBLE_DEVICES=
cd $SP || exit 1
nice -n 5 $B/warpspec check --cpu --build-only --json --max-code-mb 0 --max-temps 0 --cache-dir $S/sweep/cache $M.tla $C.cfg > $O.json 2> $O.err
python3 -c "import json;print(json.load(open('$O.json'))['cache']['dir'])"

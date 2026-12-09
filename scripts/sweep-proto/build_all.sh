#!/bin/bash
S=/tmp/claude-1004/-scratch-eslaught-realm/1cccc3eb-fc32-4c1f-a02d-70ec77af438a/scratchpad
while read m c; do
  d=$($S/sweep/build_model.sh $S/bin-r3b $S/nb2/specs $m $c $S/sweep/models/$m-$c 2>/dev/null)
  echo "$m $c $d"
done < $S/sweep/small-list.txt > $S/sweep/models/dirs.txt
echo done >> $S/sweep/models/dirs.txt

#!/bin/bash
# watch_rss.sh CAP_GB LOG: every 2 s, SIGKILLs any of this agent's runners (bin-sweep or bin-r3b
# __runner) whose RSS passes CAP_GB, and logs it
S=/tmp/claude-1004/-scratch-eslaught-realm/1cccc3eb-fc32-4c1f-a02d-70ec77af438a/scratchpad
CAP=$1; LOG=$2
echo "$(date '+%F %T') rss watch up: cap ${CAP} GB" >> $LOG
while true; do
  for pid in $(pgrep -f "($S/bin-sweep/|$S/bin-sweep2/|$S/bin-r3b/)warpspec __runner"); do
    r=$(awk '/^VmRSS:/{print int($2/1e6)}' /proc/$pid/status 2>/dev/null)
    if [ -n "$r" ] && [ "$r" -gt "$CAP" ]; then
      echo "$(date '+%F %T') RSS ${r} GB > ${CAP} GB: SIGKILL $pid" >> $LOG; kill -KILL $pid
    fi
  done
  sleep 2
done

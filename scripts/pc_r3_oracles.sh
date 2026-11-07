#!/usr/bin/env bash
# CPU reference arms for PaxosCommit RM = 3 (1.36B distinct): tla-mc compiled, then TLC, both
# on 24 workers. Waits for the GPU job given as $1 to leave the queue and for the box to go
# idle first, so neither arm overlaps the GPU timing or another CPU load
#
# usage: scripts/pc_r3_oracles.sh <gpu-job-uuid>
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
job=$1
state() { homebased --json resource job show "$job" | python3 -c 'import json,sys;print(json.load(sys.stdin)["job"]["state"]["state"])'; }
while [[ $(state) == queued || $(state) == active ]]; do sleep 60; done
echo "gpu job $job is $(state) at $(TZ=America/Chicago date '+%F %T %Z')"

load1() { cut -d' ' -f1 /proc/loadavg; }
for _ in $(seq 120); do
  python3 -c "import sys;sys.exit(0 if $(load1) < 2 else 1)" && break
  sleep 60
done
uptime

cd "$here"
scripts/tlamc_bench.sh 24 specs/paxos_commit/PaxosCommit.tla PaxosCommit_rm3.cfg pc-r3-w24 | grep -v '^progress' | tail -5
# the same TLC settings as every other oracle run (scripts/tlc.sh); the box has 56 GB
scripts/tlc_bench.sh 24 specs/paxos_commit/PaxosCommit.tla PaxosCommit_rm3.cfg pc-r3-w24 | tail -8

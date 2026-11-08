#!/usr/bin/env bash
# Submits a CPU job (a corpus sweep, a long CPU arm) as a homebased task in its own user
# scope at nice 10, so it neither sits in the daemon's cgroup nor holds the load up at
# normal priority while timing jobs on the shared host wait for a quiet box. Thread caps
# are the job's own (scripts/sweep_check.py refuses more than 8)
#   scripts/cpu-submit.sh "<name>" [--timeout 6h] [--after <task>] -- <command> [args...]
set -euo pipefail
name=$1; shift
opts=()
while [[ $# -gt 0 && $1 != -- ]]; do opts+=("$1"); shift; done
[[ ${1:-} == -- ]] || { echo "usage: cpu-submit.sh <name> [homebased options] -- <command> [args...]" >&2; exit 2; }
shift
# --expand-environment=no: systemd would otherwise expand ${var} in the command itself,
# before the program (a `bash -c` script, say) sees its arguments
exec homebased task run --name "$name" "${opts[@]}" -- systemd-run --user --scope -q --nice=10 --expand-environment=no -- "$@"

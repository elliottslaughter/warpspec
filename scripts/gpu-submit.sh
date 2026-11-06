#!/usr/bin/env bash
# Submits scripts/gpu-run.sh to the homebased GPU queue; prints the job id
#   scripts/gpu-submit.sh <tag> [phases]
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
tag=$1; phases=${2:-build,check,bench,fp}
id=$(cat /proc/sys/kernel/random/uuid)
mkdir -p "$here/jobs"
log=$here/jobs/$tag-${id:0:8}.log
spec=$here/jobs/$tag-${id:0:8}.json
cat > "$spec" <<JSON
{
  "api_version": 1,
  "name": "tla-gpu $tag",
  "cwd": "$here",
  "timeout": "1h",
  "priority": "medium",
  "preempt": {"mode": "wait"},
  "resource": "gpu0",
  "steps": [
    {"type": "task", "command": ["bash", "-c", "bash '$here/scripts/gpu-run.sh' '$tag' '$phases' > '$log' 2>&1"]}
  ]
}
JSON
homebased resource job submit --job-id "$id" --spec "$spec" --quiet
echo "log: $log" >&2

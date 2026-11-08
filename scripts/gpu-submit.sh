#!/usr/bin/env bash
# Submits scripts/gpu-run.sh to the homebased GPU queue; prints the job id
#   [GPU_TIMEOUT=1h] [GPU_MEDIUM="why"] [GPU_LOW=1] scripts/gpu-submit.sh <tag> [phases]
#
# Queue rule: medium is for quick jobs (timeout 30 min or less), blockers and the jobs with
# the best chance of success; everything else is low. A quick job gets medium on its own; a
# longer one needs GPU_MEDIUM naming the blocker or the reason, which goes into the job name.
# GPU_LOW=1 puts even a quick job at low, for follow-ups nothing waits on
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
tag=$1; phases=${2:-check,bench,fp}
# a build inside the job would hold the GPU for minutes of CPU work
[[ ",$phases," == *",build,"* ]] && { echo "run scripts/build-gpu.sh as a homebased task first; build is not a GPU phase" >&2; exit 2; }
timeout=${GPU_TIMEOUT:-1h}
id=$(cat /proc/sys/kernel/random/uuid)
mkdir -p "$here/jobs"
log=$here/jobs/$tag-${id:0:8}.log
spec=$here/jobs/$tag-${id:0:8}.json
# the spec goes through a JSON serializer, so a reason or tag with quotes stays valid; the
# priority comes from the whole duration in seconds, and a duration it can't read is refused
priority=$(python3 - "$spec" "$here" "$tag" "$phases" "$log" "$timeout" "${GPU_MEDIUM:-}" "${GPU_LOW:-}" <<'PY'
import json, re, shlex, sys
spec, here, tag, phases, log, timeout, medium, low = sys.argv[1:]
if not re.fullmatch(r"(\d+[dhms])+", timeout):
    sys.exit(f"GPU_TIMEOUT={timeout!r}: use a duration such as 30m, 1h or 1h30m")
secs = sum(int(n) * {"d": 86400, "h": 3600, "m": 60, "s": 1}[u] for n, u in re.findall(r"(\d+)([dhms])", timeout))
name = f"tla-gpu {tag}"
if low:
    priority = "low"
elif secs <= 1800:
    priority = "medium"
elif medium:
    priority, name = "medium", f"{name} (medium: {medium})"
else:
    priority = "low"
cmd = f"bash {shlex.quote(here + '/scripts/gpu-run.sh')} {shlex.quote(tag)} {shlex.quote(phases)} > {shlex.quote(log)} 2>&1"
json.dump({"api_version": 1, "name": name, "cwd": here, "timeout": timeout, "priority": priority, "preempt": {"mode": "wait"}, "resource": "gpu0", "steps": [{"type": "task", "command": ["bash", "-c", cmd]}]}, open(spec, "w"), indent=2)
print(priority)
PY
)
homebased resource job submit --job-id "$id" --spec "$spec" --quiet
echo "log: $log (priority $priority, timeout $timeout)" >&2

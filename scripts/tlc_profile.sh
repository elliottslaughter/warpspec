#!/usr/bin/env bash
# TLC under Java Flight Recorder; usage: tlc_profile.sh <workers> <spec.tla> <cfg> <tag>
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$here/results/tlc"
jfr=$here/results/tlc/$4.jfr
TLC_JAVA_OPTS="-XX:StartFlightRecording=filename=$jfr,settings=profile ${TLC_JAVA_OPTS:-}" "$here/scripts/tlc_bench.sh" "$1" "$2" "$3" "$4"

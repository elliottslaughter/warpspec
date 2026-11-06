#!/usr/bin/env bash
# Run TLC with the pinned jars; usage: tlc.sh <workers> <spec.tla> <cfg> [extra TLC args]
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
workers=$1; spec=$2; cfg=$3; shift 3
heap=${TLC_HEAP:-24g}
cd "$(dirname "$spec")"
exec java -XX:+UseParallelGC -Xmx"$heap" -XX:MaxDirectMemorySize=24g \
  ${TLC_JAVA_OPTS:-} \
  -DTLA-Library="$here/tools/tlapm-lib" \
  -cp "$here/tools/tla2tools.jar:$here/tools/CommunityModules-deps.jar" \
  tlc2.TLC -workers "$workers" -config "$cfg" -nowarning -cleanup \
  -metadir "${TLC_METADIR:-/var/tmp/tlc-states}/$(basename "$cfg" .cfg)-w$workers-$$" \
  "$@" "$(basename "$spec")"

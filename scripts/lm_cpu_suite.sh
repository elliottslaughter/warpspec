#!/usr/bin/env bash
# CPU arms for LamportMutex, run one after another so they don't share cores:
# the hand-compiled checker (both successor variants, 24 and 1 threads) and tla-mc
#   scripts/lm_cpu_suite.sh
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
cd "$here"
export CPU_CMD=lm-cpu-bfs
for v in inline mask; do
  f=$([[ $v == inline ]] && echo --inline || true)
  for r in 1 2; do scripts/cpu_bench.sh lm-n4-c5-t24-$v-run$r --n 4 --max-clock 5 --threads 24 --slots 1073741824 $f; done
done
scripts/cpu_bench.sh lm-n4-c4-t24-inline --n 4 --max-clock 4 --threads 24 --inline
scripts/cpu_bench.sh lm-n4-c4-t1-inline --n 4 --max-clock 4 --threads 1 --inline
scripts/tlamc_bench.sh 24 specs/lamport_mutex/MCLamportMutex.tla MC_n4_c4.cfg lm-n4-c4-w24
scripts/tlamc_bench.sh 24 specs/lamport_mutex/MCLamportMutex.tla MC_n4_c5.cfg lm-n4-c5-w24
scripts/cpu_bench.sh lm-n4-c5-t1-inline --n 4 --max-clock 5 --threads 1 --slots 1073741824 --inline

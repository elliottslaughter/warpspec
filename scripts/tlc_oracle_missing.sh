#!/usr/bin/env bash
# TLC counts for the configs in specs/ that had no TLC log yet (oracle only, not timing)
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/tlc_bench.sh 8 specs/ewd998/EWD998.tla EWD998_N3_safety.cfg ewd998-n3-w8
scripts/tlc_bench.sh 8 specs/ewd998/MC_EWD998_big.tla MC_EWD998_big_N2.cfg ewd998big-n2-w8
for c in 8 9 10; do scripts/tlc_bench.sh 8 specs/lamport_mutex/MCLamportMutex.tla MC_c$c.cfg lm-c$c-w8; done

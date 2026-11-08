#!/usr/bin/env bash
# Second pass of run.sh: tla-mc's checkers build with target-cpu=native, whose GFNI code
# valgrind can't run, so the profiled copy builds for x86-64-v3 and is timed once unprofiled
set -euo pipefail
here=$HOME/code/tla-gpu-model-checker
S=$here/_scratch/tla-coverage-push/tlamc-prof
lib=$here/third_party/CommunityModules/modules
ts() { TZ=America/Chicago date '+%F %H:%M:%S %Z'; }
(cd "$S/crate" && RUSTFLAGS="-C target-cpu=x86-64-v3" CARGO_TARGET_DIR=$HOME/.cache/tla-gpu/target-tlamc-prof CARGO_PROFILE_RELEASE_DEBUG=line-tables-only cargo build --release --quiet)
bin=$HOME/.cache/tla-gpu/target-tlamc-prof/release/tlcgen-paxoscommit-221330f040e6f5a2
cd "$here/specs/paxos_commit"
echo "== $(ts) tla-mc v3 build, 1 worker, unprofiled; loadavg $(cut -d' ' -f1-3 /proc/loadavg)"
"$bin" -workers 1 -lib "$lib" -metadir /var/tmp/tlamc-prof -config PaxosCommit.cfg PaxosCommit.tla 2>&1 | grep -v "^progress"
rm -rf /var/tmp/tlamc-prof
echo "== $(ts) callgrind tla-mc"
valgrind --tool=callgrind --callgrind-out-file="$S/tlamc.cg" "$bin" -workers 1 -lib "$lib" -metadir /var/tmp/tlamc-prof -config PaxosCommit.cfg PaxosCommit.tla 2>&1 | grep -v "^progress" | tail -6
rm -rf /var/tmp/tlamc-prof
for k in gen tlamc; do
  callgrind_annotate --inclusive=no "$S/$k.cg" 2>/dev/null | head -60 > "$S/$k-self.txt"
  callgrind_annotate --inclusive=yes "$S/$k.cg" 2>/dev/null | head -80 > "$S/$k-incl.txt"
done
echo "== $(ts) done"

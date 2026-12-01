#!/usr/bin/env bash
# Profiles tla-mc's compiled checker and the generated CPU checker on PaxosCommit RM2 (1.32M
# states), one thread each: a rough wall time, then callgrind instruction counts
set -euo pipefail
here=$HOME/code/tla-gpu-model-checker
S=$here/_scratch/tla-coverage-push/tlamc-prof
lib=$here/third_party/CommunityModules/modules
host=$HOME/.cache/tla-gpu/target-compact/release/tla-gpu-host
ts() { TZ=America/Chicago date '+%F %H:%M:%S %Z'; }

echo "== $(ts) tla-mc build + 1-worker run; loadavg $(cut -d' ' -f1-3 /proc/loadavg)"
(cd "$here" && cargo xtask bench tlamc 1 specs/paxos_commit/PaxosCommit.tla PaxosCommit.cfg pc-r2-w1-prof) 2>&1 | grep -v "^progress"
crate=$(ls -td "$HOME"/.cache/tla-mc/gen/paxoscommit-* | head -1)
echo "crate $crate"
rm -rf "$S/crate" && cp -a "$crate" "$S/crate"
# line tables keep the release code but let callgrind attribute inlined runtime calls
(cd "$S/crate" && CARGO_TARGET_DIR=$HOME/.cache/tla-gpu/target-tlamc-prof CARGO_PROFILE_RELEASE_DEBUG=line-tables-only cargo build --release --quiet)
bin=$(ls -t "$HOME"/.cache/tla-gpu/target-tlamc-prof/release/tlcgen-paxoscommit-* | grep -v '\.d$' | head -1)
echo "bin $bin"

echo "== $(ts) generated CPU, 1 thread; loadavg $(cut -d' ' -f1-3 /proc/loadavg)"
for r in 1 2; do "$host" gen-cpu-bfs --model pc_r2 --threads 1 --slots $((1 << 22)) > "$S/gen-r$r.json"; cat "$S/gen-r$r.json"; echo; done

cd "$here/specs/paxos_commit"
echo "== $(ts) callgrind generated"
valgrind --tool=callgrind --callgrind-out-file="$S/gen.cg" "$host" gen-cpu-bfs --model pc_r2 --threads 1 --slots $((1 << 22)) 2>&1 | tail -4
echo "== $(ts) callgrind tla-mc"
valgrind --tool=callgrind --callgrind-out-file="$S/tlamc.cg" "$bin" -workers 1 -lib "$lib" -metadir /var/tmp/tlamc-prof -config PaxosCommit.cfg PaxosCommit.tla 2>&1 | grep -v "^progress" | tail -6
rm -rf /var/tmp/tlamc-prof
for k in gen tlamc; do
  callgrind_annotate --inclusive=no "$S/$k.cg" 2>/dev/null | head -60 > "$S/$k-self.txt"
  callgrind_annotate --inclusive=yes "$S/$k.cg" 2>/dev/null | head -80 > "$S/$k-incl.txt"
done
echo "== $(ts) done"

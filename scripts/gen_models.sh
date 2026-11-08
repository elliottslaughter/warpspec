#!/usr/bin/env bash
# Regenerates every model/gen/*.rs from the specs and cfgs with tla-gpu-gen
#
# usage: scripts/gen_models.sh
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
target=${GEN_TARGET:-$HOME/.cache/tla-gpu/target-gen}
(cd "$root/gen" && CARGO_TARGET_DIR=$target cargo build -q --release)
bin=$target/release/tla-gpu-gen
lib=$root/third_party/CommunityModules/modules
out=$root/model/gen
mkdir -p "$out"

# name, spec directory under specs/, module, cfg, and optional extra flags; --int-bits widens a leaf
# whose range has an unbounded side after a run reported encoding overflow
models=(
  "ewd998_n3 ewd998 EWD998.tla EWD998_N3_safety.cfg"
  "ewd998_n4 ewd998 EWD998.tla EWD998_N4_safety.cfg --int-bits 6"
  "ewd998big_n2 ewd998 MC_EWD998_big.tla MC_EWD998_big_N2.cfg"
  "ewd998big_n4 ewd998 MC_EWD998_big.tla MC_EWD998_big_N4.cfg --int-bits 6"
  "ewd998p5_n4 ewd998 MC_EWD998_big.tla MC_EWD998_p5_N4.cfg --int-bits 6"
  "lm_c6 lamport_mutex MCLamportMutex.tla MCLamportMutex.cfg"
  "lm_c7 lamport_mutex MCLamportMutex.tla MC_c7.cfg"
  "lm_c8 lamport_mutex MCLamportMutex.tla MC_c8.cfg"
  "lm_c9 lamport_mutex MCLamportMutex.tla MC_c9.cfg"
  "lm_c10 lamport_mutex MCLamportMutex.tla MC_c10.cfg"
  "lm_n4c3 lamport_mutex MCLamportMutex.tla MC_n4_c3.cfg"
  "lm_n4c4 lamport_mutex MCLamportMutex.tla MC_n4_c4.cfg"
  "lm_n4c5 lamport_mutex MCLamportMutex.tla MC_n4_c5.cfg"
  "pc_r2 paxos_commit PaxosCommit.tla PaxosCommit.cfg"
  "pc_a4 paxos_commit PaxosCommit.tla PaxosCommit_a4.cfg"
  "pc_r3 paxos_commit PaxosCommit.tla PaxosCommit_rm3.cfg"
  "kvs_small kvs MCKVS.tla MCKVSSafetySmall.cfg"
  "kvs_medium kvs MCKVS.tla MCKVSSafetyMedium.cfg"
  "kvs_large kvs MCKVS.tla MCKVSSafetyLarge.cfg"
)
for m in "${models[@]}"; do
  read -r name dir spec cfg extra <<<"$m"
  # shellcheck disable=SC2086
  (cd "$root/specs/$dir" && "$bin" "$spec" "$cfg" "$out/$name.rs" --lib "$lib" $extra 2>&1 | grep -v '^note:' || true)
done

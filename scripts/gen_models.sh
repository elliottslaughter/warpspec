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
  "kvs_medium_nosym kvs MCKVS.tla MCKVSSafetyMediumNoSym.cfg"
  "voting sym/Paxos MCVoting.tla MCVoting.cfg --skip-liveness"
  "german_control sym/GermanProtocol MCGermanControl.tla MCGermanControl.cfg --skip-liveness"
  "german_data sym/GermanProtocol MCGermanData.tla MCGermanData.cfg --skip-liveness"
  "german_cmp sym/GermanProtocol MCGermanCMPWithMutex.tla MCGermanCMPWithMutex.cfg --skip-liveness"
  # counterexample trace fixtures (host/src/trace.rs tests); the corpus ones need corpus/examples
  "trace_diehard ../corpus/examples/specifications/DieHard DieHard.tla DieHard.cfg"
  "trace_mcdieharder ../corpus/examples/specifications/DieHard MCDieHarder.tla MCDieHarder.cfg"
  "trace_missionaries ../corpus/examples/specifications/MissionariesAndCannibals MissionariesAndCannibals.tla MissionariesAndCannibals.cfg"
  "trace_hanoi ../corpus/examples/specifications/tower_of_hanoi/Hanoi.toolbox/Model_1 MC.tla MC.cfg"
  "trace_deadlock regress TraceDeadlock.tla TraceDeadlock.cfg"
  "trace_rich regress TraceRich.tla TraceRich.cfg"
  "trace_values regress TraceValues.tla TraceValues.cfg"
  "trace_twoinv regress TraceTwoInv.tla TraceTwoInv.cfg"
)
for m in "${models[@]}"; do
  read -r name dir spec cfg extra <<<"$m"
  # shellcheck disable=SC2086
  # a model the generator now refuses must fail the run, not keep its old file
  if ! log=$(cd "$root/specs/$dir" && "$bin" "$spec" "$cfg" "$out/$name.rs" --lib "$lib" $extra 2>&1); then
    echo "$name: $log" >&2; failed=1
  fi
  grep -v '^note:' <<<"$log" || true
done
[[ ${failed:-0} == 0 ]]

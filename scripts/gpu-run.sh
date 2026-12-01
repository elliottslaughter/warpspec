#!/usr/bin/env bash
# One GPU-queue job, after scripts/build-gpu.sh built the PTX and the host: check N=3
# against TLC (plus compute-sanitizer), time N=4, then the fingerprint-capacity benchmark. lm* phases do
# the same for LamportMutex, and gen* phases for the models tla-gpu-gen wrote
#   scripts/gpu-run.sh <tag> [phases: check,bench,fp,hostfp,pcie,pciediag,compact,sizeprobe,sizetest,lmcheck,lmbench,lmbig,lmncu,
#                                     gencheck,genbench,genbig,genncu,genpc]
# TLAGPU_BIN points it at another host binary. Every run first makes a dry pass on the CPU
# (below); GPU_RUN_DRY=1 runs only that pass
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
tag=$1; phases=${2:-check,bench,fp}
bin=${TLAGPU_BIN:-$HOME/.cache/tla-gpu/target-host-gpu/release/tla-gpu-host}
has() { [[ ",$phases," == *",$1,"* ]]; }

# the dry pass runs this same script with every host call in the host's args-only mode
# (TLAGPU_ARGS_ONLY: parse and validate, then exit), so a command line the host refuses fails
# here rather than after the queue has handed over the GPU. In it, $bin is a wrapper that logs
# refusals and always succeeds so every branch runs, nvidia-smi only queries, compute-sanitizer
# and ncu check their own flags on /bin/true (once per distinct set) and then run the host
# command they wrap, outputs go to a scratch directory, and the gates and summaries see empty
# outputs, so their results are ignored
if [[ ${GPU_RUN_DRY:-} != 1 ]]; then
  GPU_RUN_DRY=1 bash "$0" "$@" || { echo "gpu-run: dry pass failed, so nothing ran on the GPU" >&2; exit 1; }
  out=$here/results/gpu/$tag
  mkdir -p "$out"
else
  dry=$(mktemp -d)
  out=$dry/out
  mkdir -p "$out"
  # a host that ignores TLAGPU_ARGS_ONLY would run every job for real, so check it first
  probe=$(TLAGPU_ARGS_ONLY=1 "$bin" cpu-bfs --n 1 --threads 1 --slots 1024 2>&1) && [[ -z $probe ]] \
    || { echo "gpu-run dry pass: $bin has no args-only mode: ${probe:0:300}" >&2; rm -rf "$dry"; exit 1; }
  export TLAGPU_ARGS_ONLY=1
  {
    echo '#!/usr/bin/env bash'
    printf 'calls=%q host=%q refused=%q\n' "$dry/calls" "$bin" "$dry/refused"
    # shellcheck disable=SC2016
    echo 'echo "$*" >> "$calls"; msg=$("$host" "$@" 2>&1) || printf "refused: %s\n  %s\n" "$*" "$msg" >> "$refused"'
  } > "$dry/host"
  chmod +x "$dry/host"
  bin=$dry/host
  touch "$dry/calls" "$dry/tools"
  refuse() { printf 'refused: %s\n  %s\n' "$1" "$2" >> "$dry/refused"; }
  wrapped() {
    local tool=$1 opts=() extra=() msg; shift
    while (( $# )) && [[ $1 != "$bin" ]]; do opts+=("$1"); shift; done
    (( $# )) || { refuse "$tool ${opts[*]}" "wraps no $bin"; return 0; }
    if ! grep -qxF -- "$tool ${opts[*]}" "$dry/tools"; then
      echo "$tool ${opts[*]}" >> "$dry/tools"
      # /bin/true makes no CUDA call, which compute-sanitizer otherwise reports as an error
      [[ $tool == compute-sanitizer ]] && extra=(--require-cuda-init no)
      msg=$(command "$tool" "${extra[@]}" "${opts[@]}" /bin/true 2>&1) || refuse "$tool ${opts[*]}" "exit $?: $(tail -c 300 <<< "$msg")"
    fi
    "$@"
  }
  nvidia-smi() { local msg; msg=$(command nvidia-smi "$@" 2>&1) || refuse "nvidia-smi $*" "exit $?: $(tail -c 300 <<< "$msg")"; }
  compute-sanitizer() { wrapped compute-sanitizer "$@"; }
  ncu() { wrapped ncu "$@"; }
  sleep() { :; }
  dry_end() {
    local st=$?
    exec >&3 2>&4
    if [[ -s $dry/refused ]]; then
      echo "gpu-run dry pass: these command lines were refused:" >&2
      cat "$dry/refused" >&2
      st=1
    elif [[ -z ${dry_finished:-} ]]; then
      echo "gpu-run dry pass stopped early (status $st):" >&2
      tail -20 "$dry/log" >&2
      (( st )) || st=1
    else
      echo "gpu-run dry pass: $(wc -l < "$dry/calls") host command lines and $(wc -l < "$dry/tools") GPU tool flag sets accepted" >&2
    fi
    rm -rf "$dry"
    exit "$st"
  }
  trap dry_end EXIT
  # the gates fail and greps miss on empty outputs; only the refusal log decides this pass
  set +e
  exec 3>&1 4>&2 > "$dry/log" 2>&1
fi

nvidia-smi --query-gpu=name,driver_version,memory.used,memory.total,utilization.gpu,clocks.sm,clocks.mem --format=csv | tee "$out/nvidia-smi.txt"

if has build; then
  # builds hold the GPU without using it; scripts/build-gpu.sh runs them as a CPU task
  echo "build runs outside the GPU queue: scripts/build-gpu.sh" >&2
  exit 2
fi

if has check; then
  "$bin" gpu-bfs --n 3 --slots $((1<<23)) --frontier $((1<<22)) | tee "$out/n3.json"
  compute-sanitizer --tool memcheck --error-exitcode 9 "$bin" gpu-bfs --n 3 --slots $((1<<23)) --frontier $((1<<22)) > "$out/n3-memcheck.txt" 2>&1 \
    && echo "memcheck clean" || { echo "memcheck failed"; tail -30 "$out/n3-memcheck.txt"; exit 1; }
  tail -3 "$out/n3-memcheck.txt"
fi

if has bench; then
  "$bin" gpu-bfs --n 4 --levels > "$out/n4-levels.json" 2> "$out/n4-levels.txt"
  for r in 1 2 3; do "$bin" gpu-bfs --n 4 | tee "$out/n4-run$r.json"; done
fi

if has size; then
  # larger configs: how many states, and do they fit in one card
  for cfg in "4 4 4 12" "4 4 3 9" "4 3 4 12" "5 3 3 9"; do
    set -- $cfg
    "$bin" gpu-bfs --n $1 --cmax $2 --pmax $3 --qmax $4 --slots 3200000000 --frontier $((1<<27)) \
      > "$out/size-n$1-c$2-p$3-q$4.json" 2> "$out/size-n$1-c$2-p$3-q$4.err" || true
    echo "n=$1 cmax=$2 pmax=$3 qmax=$4: $(cat "$out/size-n$1-c$2-p$3-q$4.json") $(tail -1 "$out/size-n$1-c$2-p$3-q$4.err")"
  done
fi

if has sizeprobe; then
  # EWD998 N=4 bounds past 4/4/12 (1.57B), to find a ~3B config for the compact size test
  for cfg in "4 5 4 12" "4 4 5 12" "4 4 4 16" "4 5 5 15"; do
    set -- $cfg
    "$bin" gpu-bfs --n $1 --cmax $2 --pmax $3 --qmax $4 --slots 3200000000 --frontier $((1<<27)) \
      > "$out/size-n$1-c$2-p$3-q$4.json" 2> "$out/size-n$1-c$2-p$3-q$4.err" || true
    echo "n=$1 cmax=$2 pmax=$3 qmax=$4: $(cat "$out/size-n$1-c$2-p$3-q$4.json") $(tail -1 "$out/size-n$1-c$2-p$3-q$4.err")"
  done
fi

if has n5; then
  # N=5: how far one card gets before the table or a frontier level overflows
  "$bin" gpu-bfs --n 5 --slots 2900000000 --frontier $((1<<28)) --levels > "$out/n5.json" 2> "$out/n5-levels.txt" || true
  cat "$out/n5.json"; grep "^level" "$out/n5-levels.txt" | tail -4; grep -m1 "checker error\|overflow" "$out/n5-levels.txt" || true
fi

if has ncu; then
  # the widest levels (16-18) of N=4; launch 0 is the seed kernel
  ncu --clock-control none --kernel-name ewd998_expand --launch-skip 16 --launch-count 1 \
    --section SpeedOfLight --section MemoryWorkloadAnalysis --section Occupancy --section WarpStateStats \
    "$bin" gpu-bfs --n 4 > "$out/ncu-n4-level17.txt" 2>&1 || true
  grep -E "Throughput|Duration|Achieved Occupancy|Hit Rate|Stall|Memory \[%\]|DRAM" "$out/ncu-n4-level17.txt" | head -40
fi

if has fp; then
  "$bin" fp-bench --slots $((1<<31)) --batch $((1<<27)) --max-load 0.92 | tee "$out/fp-16gb.json"
  "$bin" fp-bench --slots 3500000000 --batch $((1<<28)) --max-load 0.92 | tee "$out/fp-28gb.json"
fi

# the same 16 GB table in pinned host memory the GPU reaches over PCIe, then the device
# table once more in the same job as the reference
if has hostfp; then
  "$bin" fp-bench --host --slots $((1<<31)) --batch $((1<<27)) --max-load 0.92 | tee "$out/hostfp-16gb.json"
  "$bin" fp-bench --slots $((1<<31)) --batch $((1<<27)) --max-load 0.92 | tee "$out/devfp-16gb.json"
fi

# pinned host <-> device copy bandwidth, after a short fill of a 4 GB host table
if has pciediag; then
  # the negotiated link, sampled while copies run, and the copy cases themselves
  "$bin" pcie-bench --reps 40 > "$out/pcie-bench.json" &
  bench=$!
  sleep 3
  nvidia-smi -q | grep -A14 "GPU Link Info" > "$out/link-under-load.txt" || true
  nvidia-smi --query-gpu=pcie.link.gen.current,pcie.link.width.current,pcie.link.gen.max,pcie.link.width.max --format=csv >> "$out/link-under-load.txt"
  wait $bench
  cat "$out/pcie-bench.json"
fi

if has pcie; then
  "$bin" fp-bench --host --slots $((1<<29)) --batch $((1<<26)) --max-load 0.2 | tee "$out/pcie.json"
fi

lm() { "$bin" lm-gpu-bfs "$@"; }
summ() { python3 -c "import json,sys;d=json.load(sys.stdin);print(d['n'],d['max_clock'],'inline' if d['extra']['inline'] else 'mask','distinct',d['distinct'],'generated',d['generated_all'],'depth',d['depth'],'widest',d['widest_level'],'s',round(d['seconds'],4))"; }
# mask = lamport_expand (one emit site), inline = lamport_expand_inline (the ablation)
variants=(mask inline)
vflag() { [[ $1 == inline ]] && echo --inline || true; }

if has lmcheck; then
  # TLC: N=3 c6 724274/2729079/61, N=3 c7 1528797/5694623/67, N=4 c3 955798/7302151/33
  for v in "${variants[@]}"; do
    for a in "3 6" "3 7" "4 3"; do set -- $a; lm --n $1 --max-clock $2 $(vflag $v) | tee "$out/lm-n$1-c$2-$v.json" | summ; done
    compute-sanitizer --tool memcheck --error-exitcode 9 "$bin" lm-gpu-bfs --n 3 --max-clock 6 $(vflag $v) > "$out/lm-memcheck-$v.txt" 2>&1 \
      && echo "memcheck clean ($v)" || { echo "memcheck failed ($v)"; tail -30 "$out/lm-memcheck-$v.txt"; exit 1; }
  done
fi

if has lmbench; then
  # TLC: N=4 c4 37706250/274500203/51
  for v in "${variants[@]}"; do
    lm --n 4 --max-clock 4 --levels $(vflag $v) > "$out/lm-n4-c4-levels-$v.json" 2> "$out/lm-n4-c4-levels-$v.txt"
    summ < "$out/lm-n4-c4-levels-$v.json"
    for r in 1 2 3; do lm --n 4 --max-clock 4 $(vflag $v) | tee "$out/lm-n4-c4-$v-run$r.json" | summ; done
  done
fi

if has lmbig; then
  # N=4 c5, TLC: 561679480/4003020830/65; widest level 34.1M states
  for v in "${variants[@]}"; do
    big=(--n 4 --max-clock 5 --slots "${LM_SLOTS:-1073741824}" --frontier "${LM_FRONTIER:-67108864}" $(vflag $v))
    lm "${big[@]}" --levels > "$out/lm-n4-c5-levels-$v.json" 2> "$out/lm-n4-c5-levels-$v.txt" || { tail -5 "$out/lm-n4-c5-levels-$v.txt"; exit 1; }
    summ < "$out/lm-n4-c5-levels-$v.json"
    for r in 1 2; do lm "${big[@]}" | tee "$out/lm-n4-c5-$v-run$r.json" | summ; done
  done
fi

if has lmncu; then
  # level 26 of N=4 c4, one of the widest (launch 0 is level 1)
  for v in "${variants[@]}"; do
    ncu --clock-control none --kernel-name regex:lamport_expand --launch-skip "${LM_NCU_SKIP:-25}" --launch-count 1 \
      --section SpeedOfLight --section MemoryWorkloadAnalysis --section Occupancy --section WarpStateStats --section LaunchStats \
      --section ComputeWorkloadAnalysis --section SourceCounters --section InstructionStats \
      "$bin" lm-gpu-bfs --n 4 --max-clock 4 $(vflag $v) > "$out/lm-ncu-n4-c4-$v.txt" 2>&1 || true
    echo "== ncu $v"
    grep -E "Duration|DRAM Throughput|Compute \(SM\) Throughput|Achieved Occupancy|Registers Per|L1/TEX Hit|L2 Hit|Executed Ipc Active|Branch Efficiency|Avg. Divergent|Warp Cycles Per Issued|Avg. Active Threads Per Warp|Executed Instructions  " "$out/lm-ncu-n4-c4-$v.txt"
  done
fi

# generated models (model/gen, scripts/gen_models.sh): name, slots, frontier, and TLC's
# distinct/generated/depth from results/tlc
gen_models=(
  "ewd998_n3 $((1<<23)) $((1<<22)) 1520618/11238019/59"
  "ewd998_n4 $((1<<29)) $((1<<27)) 248006200/2696907118/104"
  "ewd998big_n2 $((1<<20)) $((1<<20)) 16354/83308/35"
  "lm_c6 $((1<<22)) $((1<<20)) 724274/2729079/61"
  "lm_c7 $((1<<23)) $((1<<21)) 1528797/5694623/67"
  "lm_c8 $((1<<23)) $((1<<21)) 2763329/10216216/72"
  "lm_c9 $((1<<24)) $((1<<21)) 4508936/16590792/80"
  "lm_c10 $((1<<24)) $((1<<22)) 6859761/25165148/89"
  "lm_n4c3 $((1<<22)) $((1<<20)) 955798/7302151/33"
  "lm_n4c4 $((1<<27)) $((1<<24)) 37706250/274500203/51"
  "lm_n4c5 $((1<<30)) $((1<<26)) 561679480/4003020830/65"
  "pc_r2 $((1<<22)) $((1<<20)) 1321761/16959159/28"
)
gsumm() { python3 -c "import json,sys;d=json.load(sys.stdin);print(d['spec'],'inline' if d['extra']['inline'] else 'mask','distinct',d['distinct'],'generated',d['generated_all'],'depth',d['depth'],'s',round(d['seconds'],4))"; }
# prints PASS or FAIL against the expected distinct/generated/depth
gate() { python3 -c "import json,sys;d=json.load(open(sys.argv[1]));e=sys.argv[2];g='%d/%d/%d'%(d['distinct'],d['generated_all'],d['depth']);print(('PASS' if g==e else 'FAIL'),d['spec'],'inline' if d['extra']['inline'] else 'mask',g,'want',e)" "$1" "$2"; }

if has compact; then
  # the compact visited set against the 8-byte table: small tables at 0.85 load, then the
  # fixed 40-bit layout of the big runs (2^28 buckets, 17 GB of VRAM) at 0.9; any failure
  # fails the job once the phase ends. A small table's wide entries leave 9 a bucket, and its
  # first failed insert comes anywhere from 0.90 to 0.94 load with the insert order (lm_c6
  # filled at 0.897 on the GPU and 0.930 on the CPU), so this checks counts, not capacity
  small="ewd998_n3:$((1<<23)):$((1<<22)) ewd998big_n2:$((1<<20)):$((1<<20)) lm_c6:$((1<<22)):$((1<<20)) lm_n4c3:$((1<<22)):$((1<<20)) lm_n4c4:$((1<<27)):$((1<<24))"
  bad=0
  for load in 0.85; do
    python3 "$here/scripts/compact_check.py" --gpu --load $load "$bin" $small > "$out/compact-small-$load.tsv" || bad=1
    cat "$out/compact-small-$load.tsv"
  done
  python3 "$here/scripts/compact_check.py" --gpu --wide "$bin" "ewd998_n4:$((1<<29)):$((1<<27))" > "$out/compact-wide.tsv" || bad=1
  cat "$out/compact-wide.tsv"
  if compute-sanitizer --tool memcheck --error-exitcode 9 "$bin" gen-gpu-bfs --model lm_c6 --slots $((1<<23)) --frontier $((1<<22)) --compact 100000 > "$out/compact-memcheck.txt" 2>&1; then
    echo "memcheck clean (compact lm_c6)"
  else
    echo "memcheck failed (compact lm_c6)"; tail -30 "$out/compact-memcheck.txt"; bad=1
  fi
  [[ $bad == 0 ]] || { echo "compact phase FAILED"; compact_failed=1; }
fi

if has gencheck; then
  for v in "${variants[@]}"; do
    for m in "${gen_models[@]}"; do
      read -r name slots front want <<<"$m"
      "$bin" gen-gpu-bfs --model "$name" --slots "$slots" --frontier "$front" $(vflag $v) > "$out/gen-$name-$v.json" 2> "$out/gen-$name-$v.err" \
        || { echo "FAIL $name $v: $(tail -3 "$out/gen-$name-$v.err")"; continue; }
      gate "$out/gen-$name-$v.json" "$want"
    done
    for name in ewd998_n3 lm_c6; do
      compute-sanitizer --tool memcheck --error-exitcode 9 "$bin" gen-gpu-bfs --model $name --slots $((1<<23)) --frontier $((1<<22)) $(vflag $v) > "$out/gen-memcheck-$name-$v.txt" 2>&1 \
        && echo "memcheck clean ($name $v)" || { echo "memcheck failed ($name $v)"; tail -30 "$out/gen-memcheck-$name-$v.txt"; }
    done
  done
fi

if has genbench; then
  # hand-compiled (A) against generated (B), in ABBA rounds so drift hits both alike
  ewd_a() { "$bin" gpu-bfs --n 4; }
  ewd_b() { "$bin" gen-gpu-bfs --model ewd998_n4 --slots $((1<<29)) --frontier $((1<<27)) "$@"; }
  lm_a() { "$bin" lm-gpu-bfs --n 4 --max-clock 5 --slots $((1<<30)) --frontier $((1<<26)) "$@"; }
  lm_b() { "$bin" gen-gpu-bfs --model lm_n4c5 --slots $((1<<30)) --frontier $((1<<26)) "$@"; }
  t() { python3 -c "import json,sys;d=json.load(sys.stdin);print(round(d['seconds'],4),d['distinct'],d['generated_all'],d['depth'])"; }
  ewd_a > /dev/null; ewd_b > /dev/null
  for r in 1 2 3; do
    echo "ewd r$r hand $(ewd_a | tee "$out/bench-ewd-hand-r$r-a.json" | t) gen $(ewd_b | tee "$out/bench-ewd-gen-r$r-a.json" | t) gen-inline $(ewd_b --inline | tee "$out/bench-ewd-geninline-r$r.json" | t) gen $(ewd_b | tee "$out/bench-ewd-gen-r$r-b.json" | t) hand $(ewd_a | tee "$out/bench-ewd-hand-r$r-b.json" | t)"
  done
  lm_a > /dev/null; lm_b > /dev/null
  for r in 1 2; do
    echo "lm r$r hand $(lm_a | tee "$out/bench-lm-hand-r$r-a.json" | t) gen $(lm_b | tee "$out/bench-lm-gen-r$r-a.json" | t) gen-inline $(lm_b --inline | tee "$out/bench-lm-geninline-r$r.json" | t) hand-inline $(lm_a --inline | tee "$out/bench-lm-handinline-r$r.json" | t) gen $(lm_b | tee "$out/bench-lm-gen-r$r-b.json" | t) hand $(lm_a | tee "$out/bench-lm-hand-r$r-b.json" | t)"
  done
  ewd_b --levels > "$out/gen-ewd998_n4-levels.json" 2> "$out/gen-ewd998_n4-levels.txt"
  lm_b --levels > "$out/gen-lm_n4c5-levels.json" 2> "$out/gen-lm_n4c5-levels.txt"
fi

if has genbig; then
  # EWD998 under BigConstraint at N=4, TLC 1566720292/17449320058/135
  big=(--slots 2600000000 --frontier $((1<<27)))
  "$bin" gen-gpu-bfs --model ewd998big_n4 "${big[@]}" > "$out/gen-ewd998big_n4-mask.json" 2> "$out/gen-ewd998big_n4-mask.err" \
    && gate "$out/gen-ewd998big_n4-mask.json" 1566720292/17449320058/135 || tail -3 "$out/gen-ewd998big_n4-mask.err"
  "$bin" gpu-bfs --n 4 --cmax 4 --pmax 4 --qmax 12 "${big[@]}" | tee "$out/hand-ewd998big_n4.json" | python3 -c "import json,sys;d=json.load(sys.stdin);print('hand big',d['distinct'],d['generated_all'],d['depth'],round(d['seconds'],4))"
  "$bin" gen-gpu-bfs --model ewd998big_n4 "${big[@]}" | gsumm
fi

if has sizetest; then
  # interim size test, GPU arm: EWD998 N=4 at pending <= 5 (2127805446 states) and under
  # BigConstraint (1566720292) on the compact set sized for 0.9 load, gated on the hand
  # kernel's counts; the --levels run gives the per-level candidates that size the CPU arm
  nbfor() { python3 -c "
import sys
d, load = int(sys.argv[1]), 0.9
per = lambda nb: 504 // ((36 if nb >= 1 << 28 else 64 - (nb.bit_length() - 1)) + 4)
lo, hi = 16, 1 << 32
while lo < hi:
    mid = (lo + hi) // 2
    lo, hi = (lo, mid) if mid * per(mid) * load >= d else (mid + 1, hi)
print(lo)" "$1"; }
  sz_bad=0
  for row in "ewd998p5_n4 2127805446/23823264566/136" "ewd998big_n4 1566720292/17449320058/135"; do
    read -r m want <<< "$row"
    nb=$(nbfor "${want%%/*}")
    args=(--model "$m" --compact "$nb" --slots $((1<<29)) --frontier $((1<<28)))
    "$bin" gen-gpu-bfs "${args[@]}" --levels > "$out/size-$m-levels.json" 2> "$out/size-$m-levels.txt" || { tail -3 "$out/size-$m-levels.txt"; sz_bad=1; continue; }
    gate "$out/size-$m-levels.json" "$want" | grep -q ^PASS || sz_bad=1
    gate "$out/size-$m-levels.json" "$want"
    for r in 1 2; do
      "$bin" gen-gpu-bfs "${args[@]}" > "$out/size-$m-r$r.json" 2> "$out/size-$m-r$r.err" || { tail -3 "$out/size-$m-r$r.err"; sz_bad=1; continue; }
      gate "$out/size-$m-r$r.json" "$want" | grep -q ^PASS || { gate "$out/size-$m-r$r.json" "$want"; sz_bad=1; }
      python3 -c "import json,sys;d=json.load(open(sys.argv[1]));c=d['extra']['compact'];print(sys.argv[2],'r'+sys.argv[3],d['distinct'],d['generated_all'],d['depth'],round(d['seconds'],3),'s',c['buckets'],'buckets',round(c['load'],4),'load',round(c['bytes_per_state'],2),'B/state')" "$out/size-$m-r$r.json" "$m" "$r"
    done
  done
  [[ $sz_bad == 0 ]] || { echo "sizetest phase FAILED"; compact_failed=1; }
fi

if has kvs; then
  # KeyValueStore safety configs, which the manifest records no counts for: Small and Medium
  # against TLC runs (results/tlc/kvs-safety-*; TLC reports Medium's depth as 23 with eight
  # workers and 22 with one, which is the BFS depth), then Large, which fills the CPU's 2^28-slot
  # table and has no recorded counts, on the largest compact set that fits beside its level
  # table and frontier (2^28 buckets, 17.2 GB, about 2.9B states at 0.9 load). kvs1 stopped
  # with 241M candidates at level 20 and more at 21 in a 2^28 frontier, so the candidate
  # buffer gets 450M while the two frontier buffers, which hold only new states, get 200M:
  # 17.2 + 5.1 (level table) + 3.6 + 3.2 = 29.1 GB of the card's 32.6
  kvs_bad=0
  for row in "kvs_small 3409605/56349379/23" "kvs_medium 17220672/365609473/22"; do
    read -r m want <<< "$row"
    for v in "${variants[@]}"; do
      "$bin" gen-gpu-bfs --model "$m" --slots $((1<<27)) --frontier $((1<<25)) $(vflag $v) > "$out/kvs-$m-$v.json" 2> "$out/kvs-$m-$v.err" || { tail -3 "$out/kvs-$m-$v.err"; kvs_bad=1; continue; }
      gate "$out/kvs-$m-$v.json" "$want" | grep -q ^PASS || kvs_bad=1
      gate "$out/kvs-$m-$v.json" "$want"
    done
  done
  # a candidate buffer whose byte count wraps must be refused before anything is allocated,
  # not handed to the kernels as a capacity larger than the buffer
  if "$bin" gen-gpu-bfs --model kvs_small --compact $((1<<20)) --slots $((1<<20)) --frontier $((1<<20)) --candidates $((1<<62)) > /dev/null 2> "$out/kvs-oversize.err"; then
    echo "oversized --candidates ran"; kvs_bad=1
  elif grep -q "doesn't fit in memory" "$out/kvs-oversize.err"; then
    echo "oversized --candidates refused"
  else
    tail -3 "$out/kvs-oversize.err"; kvs_bad=1
  fi
  large=(--model kvs_large --compact $((1<<28)) --slots 640000000 --frontier 200000000 --candidates 450000000)
  if "$bin" gen-gpu-bfs "${large[@]}" --levels > "$out/kvs-large-levels.json" 2> "$out/kvs-large-levels.txt"; then
    "$bin" gen-gpu-bfs "${large[@]}" > "$out/kvs-large-r1.json" 2> "$out/kvs-large-r1.err" || { tail -3 "$out/kvs-large-r1.err"; kvs_bad=1; }
    for f in levels r1; do
      [[ -s $out/kvs-large-$f.json ]] && python3 -c "import json,sys;d=json.load(open(sys.argv[1]));c=d['extra']['compact'];print('kvs_large',sys.argv[2],d['distinct'],d['generated_all'],d['depth'],round(d['seconds'],3),'s load',round(c['load'],4))" "$out/kvs-large-$f.json" "$f"
    done
    # the repeat must count the same as the --levels run
    cmp -s <(python3 -c "import json,sys;d=json.load(open(sys.argv[1]));print(d['distinct'],d['generated_all'],d['depth'])" "$out/kvs-large-levels.json") \
      <(python3 -c "import json,sys;d=json.load(open(sys.argv[1]));print(d['distinct'],d['generated_all'],d['depth'])" "$out/kvs-large-r1.json" 2>/dev/null) || { echo "kvs_large repeat differs"; kvs_bad=1; }
  else
    tail -3 "$out/kvs-large-levels.txt"; kvs_bad=1
  fi
  [[ $kvs_bad == 0 ]] || { echo "kvs phase FAILED"; compact_failed=1; }
fi

if has sym; then
  # the Examples SYMMETRY models against TLC's manifest counts (tlaplus/Examples ca16805),
  # pre-registered in research symmetry-2026-11-08.md; voting and german_data
  # permute two sets. fastpaxos (13.6 MB of Rust) did not get through the PTX build in 2 h. kvs_medium (TLC w1) is gated by the kvs phase. kvs_medium_nosym is the
  # same cfg without SYMMETRY, the overhead A/B's control (TLC w1: results/tlc/kvs-safety-medium-nosym-w1.log)
  sym_bad=0
  for row in "voting 77/451/11" "german_data 852/2493/19" "german_control 735/1946/19" \
             "german_cmp 1107/3281/19" "kvs_medium_nosym 34433280/731042817/22"; do
    read -r m want <<<"$row"
    for v in "${variants[@]}"; do
      "$bin" gen-gpu-bfs --model "$m" --slots $((1<<27)) --frontier $((1<<26)) $(vflag $v) > "$out/sym-$m-$v.json" 2> "$out/sym-$m-$v.err" || { echo "FAIL $m $v: $(tail -3 "$out/sym-$m-$v.err")"; sym_bad=1; continue; }
      gate "$out/sym-$m-$v.json" "$want" | grep -q ^PASS || sym_bad=1
      gate "$out/sym-$m-$v.json" "$want"
      [[ $m == kvs_medium_nosym ]] && continue
      # the canonicalizer runs wherever a state is fingerprinted: in expand, and in filter and
      # vinsert on the compact set, so the small models also run on the compact set, and every
      # one of those runs repeats under memcheck
      "$bin" gen-gpu-bfs --model "$m" --compact $((1<<20)) --slots $((1<<20)) --frontier $((1<<18)) $(vflag $v) > "$out/sym-$m-$v-compact.json" 2> "$out/sym-$m-$v-compact.err" || { echo "FAIL $m $v compact: $(tail -3 "$out/sym-$m-$v-compact.err")"; sym_bad=1; continue; }
      gate "$out/sym-$m-$v-compact.json" "$want" | grep -q ^PASS || sym_bad=1
      echo "compact: $(gate "$out/sym-$m-$v-compact.json" "$want")"
      for set in plain compact; do
        cflag=(); [[ $set == compact ]] && cflag=(--compact $((1<<20)))
        compute-sanitizer --tool memcheck --error-exitcode 9 "$bin" gen-gpu-bfs --model "$m" "${cflag[@]}" --slots $((1<<20)) --frontier $((1<<18)) $(vflag $v) > "$out/sym-memcheck-$m-$v-$set.txt" 2>&1 \
          && echo "memcheck clean ($m $v $set)" || { echo "memcheck failed ($m $v $set)"; tail -30 "$out/sym-memcheck-$m-$v-$set.txt"; sym_bad=1; }
      done
    done
  done
  [[ $sym_bad == 0 ]] || { echo "sym phase FAILED"; compact_failed=1; }
fi

if has genncu; then
  # one of the widest levels of each: EWD998 N4 level 17 (hand launch 0 is the seed,
  # generated launch 0 is level 1), LamportMutex N=4 c4 level 26
  sec=(--section SpeedOfLight --section MemoryWorkloadAnalysis --section Occupancy --section WarpStateStats --section LaunchStats --section ComputeWorkloadAnalysis --section InstructionStats)
  ncu --clock-control none --kernel-name ewd998_expand --launch-skip 16 --launch-count 1 "${sec[@]}" "$bin" gpu-bfs --n 4 > "$out/ncu-ewd-hand.txt" 2>&1 || true
  ncu --clock-control none --kernel-name ewd998_n4_expand --launch-skip 16 --launch-count 1 "${sec[@]}" "$bin" gen-gpu-bfs --model ewd998_n4 --slots $((1<<29)) --frontier $((1<<27)) > "$out/ncu-ewd-gen.txt" 2>&1 || true
  ncu --clock-control none --kernel-name lamport_expand --launch-skip 25 --launch-count 1 "${sec[@]}" "$bin" lm-gpu-bfs --n 4 --max-clock 4 > "$out/ncu-lm-hand.txt" 2>&1 || true
  ncu --clock-control none --kernel-name lm_n4c4_expand --launch-skip 25 --launch-count 1 "${sec[@]}" "$bin" gen-gpu-bfs --model lm_n4c4 > "$out/ncu-lm-gen.txt" 2>&1 || true
  for f in ewd-hand ewd-gen lm-hand lm-gen; do
    echo "== ncu $f"
    grep -E "Duration|DRAM Throughput|Compute \(SM\) Throughput|Achieved Occupancy|Registers Per|L2 Hit|Executed Ipc Active|Avg. Divergent|Warp Cycles Per Issued|Executed Instructions  " "$out/ncu-$f.txt"
  done
fi

if has genpc; then
  # PaxosCommit, the unseen spec: four acceptors (21.2M distinct; TLC count pending when
  # written, so the CPU checker's is the reference), then RM = 3 (1.36B distinct, widest
  # level 148.3M states of 40 bytes) for timing
  for v in "${variants[@]}"; do
    "$bin" gen-gpu-bfs --model pc_a4 --slots $((1<<26)) --frontier $((1<<22)) $(vflag $v) > "$out/gen-pc_a4-$v.json" \
      && gate "$out/gen-pc_a4-$v.json" 21180165/299056063/34
  done
  r3=(--model pc_r3 --slots 1800000000 --frontier 150000000)
  "$bin" gen-gpu-bfs "${r3[@]}" --levels > "$out/gen-pc_r3-levels.json" 2> "$out/gen-pc_r3-levels.txt" || { tail -5 "$out/gen-pc_r3-levels.txt"; exit 1; }
  gate "$out/gen-pc_r3-levels.json" 1357590081/25802622634/41
  for r in 1 2; do
    for v in "${variants[@]}"; do "$bin" gen-gpu-bfs "${r3[@]}" $(vflag $v) | tee "$out/gen-pc_r3-$v-r$r.json" | gsumm; done
  done
fi

# the dry pass ends here, whatever the gates made of its empty outputs
[[ ${GPU_RUN_DRY:-} == 1 ]] && { dry_finished=1; exit 0; }
# a failed compact check fails the job, after the later phases have run
[[ ${compact_failed:-0} == 0 ]]

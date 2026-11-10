#!/usr/bin/env python3
"""Checks the compact visited set (model/cset.rs) against the 8-byte table: runs each model
with gen-cpu-bfs (or gen-gpu-bfs with --gpu) twice, plain and with --compact sized for a
target load (the fewest buckets that hold the plain run's distinct count), and fails unless
distinct, both generated counts, depth and widest level agree

  scripts/compact_check.py [--gpu] [--load 0.9] [--wide] HOST_BINARY MODEL[:SLOTS:FRONTIER]...

SLOTS (and on the GPU FRONTIER) go to the plain run; the compact run's level table gets the
same SLOTS on the CPU and 2 x FRONTIER on the GPU. --wide uses at least 2^28 buckets, the
fixed 40-bit layout the big runs use (17 GB). A load past what the chains hold (0.97 fails,
0.9 holds) stops the compact run with table full, which counts as a failure here. Under
TLAGPU_ARGS_ONLY (scripts/gpu-run.sh's dry pass) the host only checks each command line and
prints nothing, so the compact run is sized for one state and nothing is compared"""
import argparse, json, os, subprocess, sys

ap = argparse.ArgumentParser()
ap.add_argument("--gpu", action="store_true")
ap.add_argument("--wide", action="store_true")
ap.add_argument("--load", type=float, default=0.9)
ap.add_argument("host")
ap.add_argument("models", nargs="+")
a = ap.parse_args()
args_only = "TLAGPU_ARGS_ONLY" in os.environ


def per(nb):
    """Entries a bucket holds, as cset::Geo::new computes it"""
    k = nb.bit_length() - 1
    rbits = 36 if nb >= 1 << 28 else 64 - k
    return 504 // (rbits + 4)


def run(model, *extra):
    cmd = [a.host, "gen-gpu-bfs" if a.gpu else "gen-cpu-bfs", "--model", model, *extra]
    p = subprocess.run(cmd, capture_output=True, text=True)
    if p.returncode != 0:
        return {"error": (p.stdout + p.stderr).strip()[-300:]}
    return {"distinct": 1} if args_only else json.loads(p.stdout)


bad = 0
for spec in a.models:
    m, *sizes = spec.split(":")
    if not sizes:
        plain_args, comp_args = [], []
    elif a.gpu:
        plain_args = ["--slots", sizes[0], "--frontier", sizes[1]]
        comp_args = ["--slots", str(2 * int(sizes[1])), "--frontier", sizes[1]]
    else:
        plain_args = comp_args = ["--slots", sizes[0]]
    plain = run(m, *plain_args)
    if "error" in plain:
        print(f"{m}\tplain run failed: {plain['error']}")
        bad += 1
        continue
    d = plain["distinct"]
    # the fewest buckets whose own layout holds d at the target load; per grows with nb, so
    # capacity nb * per(nb) does too and a binary search finds it
    lo, hi = 16, 1 << 32
    while lo < hi:
        mid = (lo + hi) // 2
        lo, hi = (lo, mid) if mid * per(mid) * a.load >= d else (mid + 1, hi)
    nb = lo
    if a.wide:
        nb = max(nb, 1 << 28)
    comp = run(m, *comp_args, "--compact", str(nb))
    if "error" in comp:
        print(f"{m}\tcompact run failed at {nb} buckets: {comp['error']}")
        bad += 1
        continue
    if args_only:
        continue
    keys = ("distinct", "generated_all", "generated_in_model", "depth", "widest_level")
    if "compact" not in comp["extra"]:
        print(f"{m}\tcompact run reported no compact table")
        bad += 1
        continue
    same = all(plain[k] == comp[k] for k in keys)
    c = comp["extra"]["compact"] if "compact" in comp["extra"] else {}
    print(f"{m}\t{'OK' if same else 'MISMATCH'}\t" + "/".join(str(plain[k]) for k in keys) + "\t" + "/".join(str(comp[k]) for k in keys) + f"\tbuckets {nb} load {c.get('load', 0):.3f} {c.get('bytes_per_state', 0):.2f} B/state\tplain {plain['seconds']:.3f} s compact {comp['seconds']:.3f} s")
    bad += not same

sys.exit(1 if bad else 0)

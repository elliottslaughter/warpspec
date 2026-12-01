#!/usr/bin/env python3
"""Runs tla-gpu-gen on every spec and cfg the tlaplus/Examples manifests list, and
writes one row per model to results/gen/sweep.tsv: the outcome and the first error. Runs with
--skip-liveness, so a model with PROPERTY entries counts as generated for its safety part, and
without --lib, so CommunityModules come from the generator's built-in copy. SWEEP_GEN names another generator binary, as in scripts/sweep_check.py"""
import json, os, pathlib, re, subprocess, sys

root = pathlib.Path(__file__).resolve().parent.parent
ex = root / "corpus/examples"
gen = os.path.abspath(os.environ.get("SWEEP_GEN", pathlib.Path.home() / ".cache/tla-gpu/target-gen/release/tla-gpu-gen"))
out = root / "results/gen/sweep.tsv"
rows = []
for man in sorted(ex.glob("specifications/*/manifest.json")):
    d = json.loads(man.read_text())
    for m in d.get("modules", []):
        for model in m.get("models", []):
            if model.get("mode") != "exhaustive search":
                continue
            spec = ex / m["path"]
            cfg = ex / model["path"]
            try:
                p = subprocess.run([gen, spec.name, str(cfg), "/dev/null", "--skip-liveness"], cwd=spec.parent, capture_output=True, text=True, timeout=120)
                text = re.sub(r"\x1b\[[0-9;]*m", "", p.stdout + p.stderr)
                if p.returncode == 0:
                    first = text.strip().splitlines()[0] if text.strip() else ""
                    outcome, err = "ok", first.split(": ", 1)[-1]
                else:
                    m2 = re.search(r"0: (.*)", text)
                    outcome, err = "rejected", (m2.group(1) if m2 else text.strip()[-200:])
            except subprocess.TimeoutExpired:
                outcome, err = "timeout", "over 120 s"
            rows.append((model["path"], outcome, model.get("distinctStates", ""), err.replace("\t", " ")[:300]))
out.parent.mkdir(parents=True, exist_ok=True)
with out.open("w") as f:
    f.write("cfg\toutcome\ttlc_distinct\tdetail\n")
    for r in rows:
        f.write("\t".join(str(x) for x in r) + "\n")
ok = sum(r[1] == "ok" for r in rows)
print(f"{ok}/{len(rows)} generated; {out}")

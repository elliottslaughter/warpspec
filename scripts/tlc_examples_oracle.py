#!/usr/bin/env python3
"""Runs TLC v1.8.0 with one worker on every exhaustive tlaplus/Examples model whose manifest
records no state counts, and writes each log to results/tlc/examples/<slug>-w1.log, where
scripts/sweep_check.py reads them. One worker makes TLC's reported depth the BFS depth.

ORACLE_CFGS (comma-separated cfg paths) runs those instead, ORACLE_JOBS how many TLC
processes run at once (4), ORACLE_TIMEOUT each run's limit in seconds (3600) and ORACLE_HEAP
each JVM's heap (6g). A model whose log already holds TLC's final counts is skipped"""
import concurrent.futures, json, os, pathlib, re, subprocess

root = pathlib.Path(__file__).resolve().parent.parent
ex = root / "corpus/examples"
tools = root / "tools"
out = root / "results/tlc/examples"
jobs = int(os.environ.get("ORACLE_JOBS", "4"))
limit = int(os.environ.get("ORACLE_TIMEOUT", "3600"))
heap = os.environ.get("ORACLE_HEAP", "6g")


def slug(cfg):
    return re.sub(r"[^a-z0-9]+", "_", cfg.removeprefix("specifications/").removesuffix(".cfg").lower())


models = []
for man in sorted(ex.glob("specifications/*/manifest.json")):
    for m in json.loads(man.read_text()).get("modules", []):
        for model in m.get("models", []):
            if model.get("mode") != "exhaustive search":
                continue
            counted = all(k in model for k in ("distinctStates", "totalStates", "stateDepth"))
            models.append((model["path"], m["path"], m.get("features", []), counted))
wanted = os.environ.get("ORACLE_CFGS")
if wanted:
    names = set(wanted.split(","))
    models = [m for m in models if m[0] in names]
else:
    models = [m for m in models if not m[3]]


def done(log):
    """Whether a log holds TLC's verdict; a run that timed out after a progress line is retried"""
    if not log.is_file():
        return False
    text = log.read_text(errors="replace")
    if "ORACLE TIMEOUT" in text:
        return False
    return bool(re.search(r"Model checking completed|Error:", text))


def run(cfg, spec, features):
    log = out / f"{slug(cfg)}-w1.log"
    if done(log):
        return f"{cfg}: cached"
    spec_path = ex / spec
    flags = ["-Dtlc2.tool.impl.Tool.cdot=true"] if "action composition" in features else []
    cmd = ["java", "-XX:+UseParallelGC", f"-Xmx{heap}", *flags,
           "-cp", f"{tools / 'tla2tools.jar'}:{tools / 'CommunityModules-deps.jar'}:{tools / 'tlapm-lib'}",
           "tlc2.TLC", "-workers", "1", "-config", str(ex / cfg), "-nowarning", "-cleanup",
           "-metadir", f"/var/tmp/tlc-oracle/{slug(cfg)}", spec_path.name]
    try:
        p = subprocess.run(cmd, cwd=spec_path.parent, capture_output=True, text=True, timeout=limit)
        text = p.stdout + p.stderr
    except subprocess.TimeoutExpired as e:
        text = (e.stdout or b"").decode(errors="replace") if isinstance(e.stdout, bytes) else (e.stdout or "")
        text += f"\nORACLE TIMEOUT after {limit} s\n"
    log.write_text(f"# {' '.join(cmd)}\n{text}")
    last = [l for l in text.splitlines() if "states generated" in l or "Error" in l or "TIMEOUT" in l]
    return f"{cfg}: {last[-1] if last else 'no result'}"


out.mkdir(parents=True, exist_ok=True)
with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
    for r in pool.map(lambda m: run(m[0], m[1], m[2]), models):
        print(r, flush=True)

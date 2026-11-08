#!/usr/bin/env python3
"""Checks every corpus model that tla-gpu-gen accepts against the counts its tlaplus/Examples
manifest records: generates each into model/sweep/, builds the host with the sweep feature,
runs the generated CPU checker and writes results/gen/sweep-check.tsv

Run scripts/gen_sweep.py first; this reads the ok rows of results/gen/sweep.tsv, plus the
generator's regression fixtures in specs/regress/, whose manifest.json gives TLC's counts in the
same format and whose rows are counted apart from the corpus.

SWEEP_CFGS (comma-separated cfg paths) checks those instead, SWEEP_GEN names another generator
binary, SWEEP_TARGET another cargo target directory, SWEEP_TIMEOUT a run's limit in seconds
(600) and SWEEP_TSV another output file"""
import json, os, pathlib, re, subprocess

root = pathlib.Path(__file__).resolve().parent.parent
ex = root / "corpus/examples"
home = pathlib.Path.home()
gen = os.environ.get("SWEEP_GEN", home / ".cache/tla-gpu/target-gen/release/tla-gpu-gen")
target = pathlib.Path(os.environ.get("SWEEP_TARGET", home / ".cache/tla-gpu/target-host-sweep"))
lib = root / "third_party/CommunityModules/modules"
out_dir = root / "model/sweep"
threads = os.environ.get("SWEEP_THREADS", "8")
# the host is shared with timing jobs that wait for a quiet box
if int(threads) > 8:
    raise SystemExit(f"SWEEP_THREADS={threads}: sweeps run on at most 8 threads")
limit = int(os.environ.get("SWEEP_TIMEOUT", "600"))

# manifest entry per cfg path, with the absolute spec and cfg paths; the fixtures' paths are
# relative to the repo, the corpus's to corpus/examples
manifest = {}
regress = root / "specs/regress/manifest.json"
for base, man in [(ex, m) for m in ex.glob("specifications/*/manifest.json")] + [(root, regress)]:
    for m in json.loads(man.read_text()).get("modules", []):
        for model in m.get("models", []):
            manifest[model["path"]] = (base / m["path"], base / model["path"], model)
fixtures = [model["path"] for m in json.loads(regress.read_text())["modules"] for model in m["models"]]

# TLC logs in results/tlc/ for manifests that record no counts, or whose depth came from a
# multi-worker run, where TLC's reported depth can exceed the BFS depth; these win
local_oracle = {
    "specifications/byzpaxos/VoteProof.cfg": "voteproof-w1",
    "specifications/Prisoners_Single_Switch/PrisonerLightUnknown.cfg": "prisonerlightunknown-w1",
    "specifications/ewd998/EWD998Small.cfg": "ewd998small-w8",
    "specifications/KeyValueStore/MCKVSSafetySmall.cfg": "kvs-safety-small-w8",
    "specifications/bosco/bosco.cfg": "bosco-w8",
}


def tlc_counts(tag):
    text = (root / f"results/tlc/{tag}.log").read_text()
    g, d = re.search(r"(\d+) states generated, (\d+) distinct", text).groups()
    depth = re.search(r"search is (\d+)", text).group(1)
    return int(d), int(g), int(depth)


rows = [l.split("\t") for l in (root / "results/gen/sweep.tsv").read_text().splitlines()[1:]]
ok = os.environ["SWEEP_CFGS"].split(",") if os.environ.get("SWEEP_CFGS") else [r[0] for r in rows if r[1] == "ok"] + fixtures
out_dir.mkdir(parents=True, exist_ok=True)


def generate(cfgs, int_bits):
    """Writes each cfg's model and models.rs listing them, then builds the host; returns the
    generated (name, cfg) pairs and a TSV row for each cfg the generator rejected"""
    out, failed = [], {}
    for cfg in cfgs:
        spec_path, cfg_path, model = manifest[cfg]
        name = "s_" + re.sub(r"[^a-z0-9]+", "_", cfg.removeprefix("specifications/").removesuffix(".cfg").lower())
        p = subprocess.run([gen, spec_path.name, str(cfg_path), str(out_dir / f"{name}.rs"), "--lib", str(lib), "--skip-liveness", "--int-bits", str(int_bits)], cwd=spec_path.parent, capture_output=True, text=True)
        if p.returncode != 0:
            # one model the generator now rejects must not hide the rest of the run
            why = (p.stdout + p.stderr).strip().splitlines()[-1:] or ["no output"]
            failed[cfg] = f"{cfg}\t{name}\t{model.get('result', '?')}\tgen failed: {why[0][:120]}\tGEN FAIL"
            continue
        out.append((name, cfg))
    with (out_dir / "models.rs").open("w") as f:
        f.write("// written by scripts/sweep_check.py\nmodels! {\n")
        for name, _ in out:
            f.write(f'    {name} => "../../model/sweep/{name}.rs",\n')
        f.write("}\n")
    # deeply nested generated successor code overflows rustc's default stack in debuginfo emission
    subprocess.run(["cargo", "build", "-q", "--release", "--features", "sweep"], cwd=root / "host", env={**os.environ, "CARGO_TARGET_DIR": str(target), "CARGO_PROFILE_RELEASE_DEBUG": "0", "RUST_MIN_STACK": str(256 << 20)}, check=True)
    return out, failed


host = target / "release/tla-gpu-host"
tsv = pathlib.Path(os.environ.get("SWEEP_TSV", root / "results/gen/sweep-check.tsv"))
lines = ["cfg\tmodel\texpected\tgot\tverdict"]


def check(name, cfg):
    """The TSV row for one generated model, run on the CPU and compared with TLC"""
    *_, model = manifest[cfg]
    res = model.get("result", "")
    # a manifest result of "unknown" means TLC never finished, so there is nothing to compare
    if res not in ("success", "safety failure", "deadlock failure", "liveness failure") and cfg not in local_oracle:
        return f"{cfg}\t{name}\t{res or '?'}\tnot run\tNO ORACLE"
    try:
        # 16M slots first; a model that fills them gets 256M (2 GB) once
        for slots in (1 << 24, 1 << 28):
            p = subprocess.run([host, "gen-cpu-bfs", "--model", name, "--threads", threads, "--slots", str(slots)], capture_output=True, text=True, timeout=limit)
            if "table full" not in p.stdout + p.stderr:
                break
    except subprocess.TimeoutExpired:
        return f"{cfg}\t{name}\t{res}\tover {limit} s\tTIMEOUT"
    text = re.sub(r"\x1b\[[0-9;]*m", "", p.stdout + p.stderr)
    if p.returncode == 0:
        r = json.loads(p.stdout)
        got = f"success {r['distinct']}/{r['generated_all']}/{r['depth']}"
    else:
        m = re.search(r"checker error: ([a-z ,]+)", text)
        got = m.group(1) if m else "crash: " + text.strip()[-120:].replace("\n", " ")
    if res == "success" and cfg in local_oracle:
        d, g, depth = tlc_counts(local_oracle[cfg])
        model = {**model, "distinctStates": d, "totalStates": g, "stateDepth": depth}
    if res == "success":
        exp = f"success {model.get('distinctStates', '?')}/{model.get('totalStates', '?')}/{model.get('stateDepth', '?')}"
        # a manifest may omit counts; then only the outcome is checked
        verdict = "PASS" if got == exp else ("PASS (outcome only)" if "?" in exp and got.startswith("success") else "FAIL")
    else:
        exp = res
        want = {"safety failure": "invariant violated", "deadlock failure": "deadlock"}.get(res, res)
        verdict = "PASS (outcome only)" if want in got else "FAIL"
    # a cfg with PROPERTY entries ran safety only; TLC's liveness verdict is not reproduced
    if "SAFETY ONLY" in (out_dir / f"{name}.rs").read_text()[:4000]:
        if res == "liveness failure":
            exp = "liveness failure"
            verdict = "SAFETY ONLY (TLC: liveness failure)" if got.startswith("success") else "FAIL"
        elif verdict.startswith("PASS"):
            verdict += " (safety only)"
    return f"{cfg}\t{name}\t{exp}\t{got}\t{verdict}"


names, failed = generate(ok, 5)
for row in failed.values():
    lines.append(row)
    print(row, flush=True)
for name, cfg in names:
    lines.append(check(name, cfg))
    print(lines[-1], flush=True)
    tsv.write_text("\n".join(lines) + "\n")

# an int that outgrows the default 5 bits of slack stops its run; regenerate those models
# with 8 bits, as a user would with --int-bits
# the error is a comma-separated list, so an overflow can share it with other failures
wide = [l.split("\t")[0] for l in lines[1:] if "encoding overflow" in l.split("\t")[3].split(", ")]
if wide:
    regen, refailed = generate(wide, 8)
    redo = {cfg: check(name, cfg) + " (--int-bits 8)" for name, cfg in regen}
    redo |= {cfg: row + " (--int-bits 8)" for cfg, row in refailed.items()}
    lines = [lines[0]] + [redo.get(l.split("\t")[0], l) for l in lines[1:]]
    for cfg in wide:
        print(redo[cfg], flush=True)

tsv.write_text("\n".join(lines) + "\n")
corpus = [l for l in lines[1:] if l.split("\t")[0] not in fixtures]
fix = [l for l in lines[1:] if l.split("\t")[0] in fixtures]
print(f"{sum(chr(9) + 'PASS' in l for l in corpus)}/{len(corpus)} agree with the manifest")
if fix:
    print(f"{sum(chr(9) + 'PASS' in l for l in fix)}/{len(fix)} regression fixtures agree with TLC")

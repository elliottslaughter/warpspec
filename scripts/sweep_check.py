#!/usr/bin/env python3
"""Checks every corpus model that tla-gpu-gen accepts against TLC: generates each into
model/sweep/, builds the host with the sweep feature in small batches, runs the generated CPU
checker and writes results/gen/sweep-check.tsv

Run scripts/gen_sweep.py first; this reads the ok rows of results/gen/sweep.tsv, plus the
generator's regression fixtures in specs/regress/, whose manifest.json gives TLC's counts in the
same format (plus `"evaluation error"` for a run TLC stops with an evaluation error, or
`"evaluation error: <name>"` for an invariant whose evaluation fails) and whose rows are
counted apart from the corpus.

The oracle for a model is, in order: a single-worker TLC log in results/tlc/examples/ (written by
scripts/tlc_examples_oracle.py), a log named in `local_oracle`, then the model's manifest entry;
a log without TLC's verdict, such as a run that timed out, is passed over.
One TLC worker makes the reported depth the BFS depth; a manifest's depth may come from several.

SWEEP_CFGS (comma-separated cfg paths) checks those instead, SWEEP_GEN names another generator
binary, SWEEP_TARGET the prefix of the cargo target directories, SWEEP_TIMEOUT a run's limit in
seconds (600), SWEEP_TSV another output file, SWEEP_BATCH the models built into one binary (4),
SWEEP_JOBS the batches built and run at once (4) and SWEEP_BUILD_TIMEOUT a batch build's limit in
seconds (2400). A model whose generated code is over 4 MB builds in a batch of its own, so a build
that times out costs no other model its row"""
import concurrent.futures, json, os, pathlib, re, shutil, signal, subprocess

root = pathlib.Path(__file__).resolve().parent.parent
ex = root / "corpus/examples"
home = pathlib.Path.home()
gen = os.environ.get("SWEEP_GEN", home / ".cache/tla-gpu/target-gen/release/tla-gpu-gen")
target = os.environ.get("SWEEP_TARGET", str(home / ".cache/tla-gpu/target-host-sweep"))
out_dir = root / "model/sweep"
threads = os.environ.get("SWEEP_THREADS", "4")
batch = int(os.environ.get("SWEEP_BATCH", "4"))
jobs = int(os.environ.get("SWEEP_JOBS", "4"))
# the host is shared with timing jobs that wait for a quiet box
if int(threads) * jobs > 16:
    raise SystemExit(f"SWEEP_THREADS={threads} x SWEEP_JOBS={jobs}: sweeps run on at most 16 threads")
limit = int(os.environ.get("SWEEP_TIMEOUT", "600"))
build_limit = int(os.environ.get("SWEEP_BUILD_TIMEOUT", "2400"))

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
    "specifications/KeyValueStore/MCKVSSafetyMedium.cfg": "kvs-safety-medium-w1",
    # specs/ewd998/EWD998_N4_safety.cfg is this cfg without its PROPERTIES, which the sweep
    # skips as liveness; the spec is the same file
    "specifications/ewd998/EWD998.cfg": "ewd998-n4-w1",
}


def slug(cfg):
    return re.sub(r"[^a-z0-9]+", "_", cfg.removeprefix("specifications/").removesuffix(".cfg").lower())


def tlc_logs(cfg):
    """The TLC logs recorded for this model, in the order they are preferred"""
    logs = [root / f"results/tlc/examples/{slug(cfg)}-w1.log"]
    if cfg in local_oracle:
        logs.append(root / f"results/tlc/{local_oracle[cfg]}.log")
    return [l for l in logs if l.is_file()]


def tlc_result(log):
    """TLC's outcome, naming the violated invariant, and for a completed search (distinct,
    generated, depth)"""
    text = log.read_text(errors="replace")
    m = re.search(r"Error: Invariant (\S+) is violated", text)
    if m:
        return f"safety failure: {m.group(1)}", None
    m = re.search(r"Error: Evaluating invariant (\S+) failed", text)
    if m:
        return f"evaluation error: {m.group(1)}", None
    if "Error: Deadlock reached" in text:
        return "deadlock failure", None
    if re.search(r"Error: Evaluating action property .+ failed", text):
        return "evaluation error", None
    m = re.search(r"Error: Action property (.+?) is violated", text)
    if m:
        # a conjunct of an instantiated module's formula is named by its location, not a name
        if m.group(1).startswith("line "):
            return "action property failure", None
        return f"action property failure: {m.group(1)}", None
    if re.search(r"Error: Property .* is violated by the initial state", text):
        return "initial property failure", None
    m = re.search(r"Error: Temporal property (\S+) was violated", text)
    if m:
        return f"liveness failure: {m.group(1)}", None
    if "Temporal properties were violated" in text:
        return "liveness failure", None
    # the final summary line; Progress lines before it carry the same words with commas
    m = re.search(r"^(\d+) states generated, (\d+) distinct states found, 0 states left on queue", text, re.M)
    depth = re.search(r"search is (\d+)", text)
    if m and depth and "Model checking completed. No error has been found" in text:
        return "success", (int(m.group(2)), int(m.group(1)), int(depth.group(1)))
    return "unknown", None


rows = [l.split("\t") for l in (root / "results/gen/sweep.tsv").read_text().splitlines()[1:]]
ok = os.environ["SWEEP_CFGS"].split(",") if os.environ.get("SWEEP_CFGS") else [r[0] for r in rows if r[1] == "ok"] + fixtures
out_dir.mkdir(parents=True, exist_ok=True)


def generate(cfg, int_bits):
    """Writes one cfg's model; returns its name, or None and a TSV row when the generator fails.
    A model whose PROPERTIES the generator cannot lower for the liveness pass is generated again
    with --skip-liveness, and its row is marked SAFETY ONLY"""
    spec_path, cfg_path, model = manifest[cfg]
    name = "s_" + slug(cfg)
    run = lambda *extra: subprocess.run([gen, spec_path.name, str(cfg_path), str(out_dir / f"{name}.rs"), "--int-bits", str(int_bits), *extra], cwd=spec_path.parent, capture_output=True, text=True)
    p = run()
    if p.returncode != 0 and "--skip-liveness" in p.stdout + p.stderr:
        p = run("--skip-liveness")
    if p.returncode != 0:
        # one model the generator now rejects must not hide the rest of the run
        why = (p.stdout + p.stderr).strip().splitlines()[-1:] or ["no output"]
        return None, f"{cfg}\t{name}\t{model.get('result', '?')}\tgen failed: {why[0][:120]}\tGEN FAIL"
    return name, None


def build(names, b, slot):
    """Builds one batch of models into its own host binary; returns its path"""
    lst = out_dir / f"batch-{b}.rs"
    with lst.open("w") as f:
        f.write("// written by scripts/sweep_check.py\nmodels! {\n")
        for name in names:
            f.write(f'    {name} => "{out_dir / name}.rs",\n')
        f.write("}\n")
    tdir = f"{target}-{slot}"
    # deeply nested generated successor code overflows rustc's default stack in debuginfo emission
    # a build-dir set in cargo's config is shared by every target dir and would serialize the
    # batches on its lock, so each slot gets its own
    env = {**os.environ, "CARGO_TARGET_DIR": tdir, "CARGO_BUILD_BUILD_DIR": f"{tdir}/build", "CARGO_PROFILE_RELEASE_DEBUG": "0", "RUST_MIN_STACK": str(256 << 20), "TLA_SWEEP_MODELS": str(lst)}
    # its own process group, so a timeout also stops the rustc processes cargo started
    p = subprocess.Popen(["cargo", "build", "-q", "--release", "--features", "sweep"], cwd=root / "host", env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, start_new_session=True)
    try:
        _, err = p.communicate(timeout=build_limit)
    except subprocess.TimeoutExpired:
        os.killpg(p.pid, signal.SIGKILL)
        p.communicate()
        return None, [f"build over {build_limit} s"]
    if p.returncode != 0:
        return None, err.strip().splitlines()[-1:] or ["build failed"]
    binp = out_dir / f"host-{b}"
    shutil.copy(f"{tdir}/release/tla-gpu-host", binp)
    return binp, None


tsv = pathlib.Path(os.environ.get("SWEEP_TSV", root / "results/gen/sweep-check.tsv"))


def outcome_matches(res, got):
    """Whether the checker's error is TLC's failure `res`, whose violated invariant is unnamed"""
    if res == "safety failure":
        # a violated action or initial-state PROPERTY conjunct is a safety failure to TLC too
        return (got.startswith("invariant violated: ") and ", " not in got) or got.startswith(("action property violated: ", "initial property violated: "))
    if res == "liveness failure":
        return got.startswith("liveness violated: ")
    if res == "initial property failure":
        return got.startswith("initial property violated: ")
    if res == "action property failure":
        return got.startswith("action property violated: ")
    # the generated checker stops on TLC's evaluation errors in an action as on an encoding
    # overflow, and names the invariant whose evaluation failed
    if res == "evaluation error":
        return got == "encoding overflow" or got.startswith(("error evaluating invariant ", "error evaluating liveness atom "))
    return got == {"deadlock failure": "deadlock"}.get(res, res)


def oracle(cfg):
    """TLC's outcome for a cfg, its counts when it completed, and where they come from"""
    *_, model = manifest[cfg]
    res = model.get("result", "")
    counts = None
    if all(k in model for k in ("distinctStates", "totalStates", "stateDepth")):
        counts = (model["distinctStates"], model["totalStates"], model["stateDepth"])
    # a log without TLC's verdict, such as a run that timed out, gives way to the next
    for log in tlc_logs(cfg):
        lres, lcounts = tlc_result(log)
        if lres != "unknown":
            return lres, lcounts, log.name
    return res, counts, "manifest"


def expected(cfg):
    """The expected column for a cfg whose model did not run"""
    res, counts, src = oracle(cfg)
    exp = f"success {'/'.join(map(str, counts))}" if res == "success" and counts else (res or "?")
    return exp + (f" [{src}]" if src != "manifest" else "")


def check(host, name, cfg):
    """The TSV row for one generated model, run on the CPU and compared with TLC"""
    res, counts, src = oracle(cfg)
    # a manifest result of "unknown" means TLC never finished, so there is nothing to compare
    if res not in ("success", "safety failure", "deadlock failure", "liveness failure", "evaluation error", "initial property failure", "action property failure") and not res.startswith(("safety failure: ", "evaluation error: ", "liveness failure: ", "action property failure: ")):
        return f"{cfg}\t{name}\t{res or '?'}\tnot run\tNO ORACLE"
    try:
        # 16M slots first; a model that fills them gets 256M (2 GB) once. The verdict needs no
        # counterexample, whose states could also read as a diagnostic here
        for slots in (1 << 24, 1 << 28):
            p = subprocess.run([host, "gen-cpu-bfs", "--model", name, "--threads", threads, "--slots", str(slots), "--no-trace"], capture_output=True, text=True, timeout=limit)
            if "table full" not in p.stdout + p.stderr:
                break
    except subprocess.TimeoutExpired:
        return f"{cfg}\t{name}\t{res}\tover {limit} s\tTIMEOUT"
    text = re.sub(r"\x1b\[[0-9;]*m", "", p.stdout + p.stderr)
    # the liveness pass prints its verdict as JSON, a violation with exit code 1
    r = None
    for line in p.stdout.splitlines():
        if line.startswith("{"):
            r = json.loads(line)
    if r is not None and r.get("status", "ok") == "ok" and p.returncode == 0:
        got = f"success {r['distinct']}/{r['generated_all']}/{r['depth']}"
    elif r is not None and r.get("status") == "liveness_violated":
        got = f"liveness violated: {r['property']}"
    elif r is not None and r.get("status") == "property_violated":
        got = f"{r['kind']} property violated: {r['property']}"
    else:
        m = re.search(r"checker error: (.+)", text)
        got = m.group(1).strip() if m else "crash: " + text.strip()[-120:].replace("\n", " ")
    if res == "success":
        exp = "success " + ("/".join(map(str, counts)) if counts else "?/?/?")
        # a manifest may omit counts; then only the outcome is checked
        verdict = "PASS" if got == exp else ("PASS (outcome only)" if counts is None and got.startswith("success") else "FAIL")
    elif res.startswith("safety failure: "):
        # TLC's log names the invariant, which must be the one reported
        exp = res
        verdict = "PASS" if got == "invariant violated: " + res.removeprefix("safety failure: ") else "FAIL"
    elif res.startswith(("liveness failure: ", "action property failure: ")):
        # TLC's log names the property
        exp = res
        kind = "liveness" if res.startswith("liveness") else "action property"
        verdict = "PASS" if got == f"{kind} violated: " + res.split(": ", 1)[1] else "FAIL"
    elif res.startswith("evaluation error: "):
        # an Assert or out-of-domain application failed while TLC evaluated this invariant
        exp = res
        verdict = "PASS" if got == "error evaluating invariant " + res.removeprefix("evaluation error: ") else "FAIL"
    else:
        exp = res
        # the one error TLC reports and nothing else, so a capacity error is no verdict
        verdict = "PASS (outcome only)" if outcome_matches(res, got) else "FAIL"
    # a cfg with PROPERTY entries ran safety only; TLC's liveness verdict is not reproduced
    if "SAFETY ONLY" in (out_dir / f"{name}.rs").read_text()[:4000]:
        if res.startswith(("liveness failure", "action property failure", "initial property failure")):
            exp = res
            verdict = f"SAFETY ONLY (TLC: {res})" if got.startswith("success") else "FAIL"
        elif verdict.startswith("PASS"):
            verdict += " (safety only)"
    if src != "manifest":
        exp += f" [{src}]"
    return f"{cfg}\t{name}\t{exp}\t{got}\t{verdict}"


def sweep(cfgs, int_bits):
    """Generates, builds and checks `cfgs`; returns a row per cfg"""
    rows, names = {}, []
    for cfg in cfgs:
        name, row = generate(cfg, int_bits)
        if name is None:
            rows[cfg] = row
            print(row, flush=True)
        else:
            names.append((name, cfg))
    big = [n for n in names if (out_dir / f"{n[0]}.rs").stat().st_size > 4 << 20]
    small = [n for n in names if n not in big]
    # the slow builds start first, so the rest overlap them
    batches = [[n] for n in big] + [small[i:i + batch] for i in range(0, len(small), batch)]
    slots = list(range(jobs))

    def work(b):
        slot = slots.pop()
        try:
            host, err = build([n for n, _ in batches[b]], b, slot)
            out = {}
            for name, cfg in batches[b]:
                if host:
                    out[cfg] = check(host, name, cfg)
                elif err[0].startswith("build over"):
                    out[cfg] = f"{cfg}\t{name}\t{expected(cfg)}\t{err[0]}\tBUILD TIMEOUT"
                else:
                    out[cfg] = f"{cfg}\t{name}\t{expected(cfg)}\tbuild failed: {err[0][:120]}\tBUILD FAIL"
                print(out[cfg], flush=True)
            return out
        finally:
            slots.append(slot)

    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        for out in pool.map(work, range(len(batches))):
            rows |= out
    return rows


rows = sweep(ok, 5)
lines = ["cfg\tmodel\texpected\tgot\tverdict"] + [rows[c] for c in ok]
tsv.write_text("\n".join(lines) + "\n")

# an int that outgrows the default 5 bits of slack stops its run; regenerate those models
# with 8 bits, as a user would with --int-bits
# the error is a comma-separated list, so an overflow can share it with other failures
wide = [l.split("\t")[0] for l in lines[1:] if any(e.startswith("encoding overflow") for e in l.split("\t")[3].split(", "))]
if wide:
    redo = {c: r + " (--int-bits 8)" for c, r in sweep(wide, 8).items()}
    lines = [lines[0]] + [redo.get(l.split("\t")[0], l) for l in lines[1:]]

tsv.write_text("\n".join(lines) + "\n")
corpus = [l for l in lines[1:] if l.split("\t")[0] not in fixtures]
fix = [l for l in lines[1:] if l.split("\t")[0] in fixtures]
print(f"{sum(chr(9) + 'PASS' in l for l in corpus)}/{len(corpus)} agree with TLC")
if fix:
    print(f"{sum(chr(9) + 'PASS' in l for l in fix)}/{len(fix)} regression fixtures agree with TLC")

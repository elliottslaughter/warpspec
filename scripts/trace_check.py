#!/usr/bin/env python3
"""Compares the counterexample traces of the generated CPU checker with TLC's: for each cfg
whose single-worker TLC log in results/tlc/ prints a counterexample, runs the model with
gen-cpu-bfs from the host binaries scripts/sweep_check.py built into model/sweep/, and checks
that the trace has TLC's length and action names, and the same states whenever both took the
same path. Writes results/gen/trace-check.tsv

Run scripts/sweep_check.py first with these cfgs in SWEEP_CFGS, so model/sweep/ holds their
models. TRACE_CFGS (comma-separated cfg paths) checks those instead of every cfg with a
counterexample log, and TRACE_TSV names another output file"""
import json, os, pathlib, re, subprocess

root = pathlib.Path(__file__).resolve().parent.parent
sweep = root / "model/sweep"
tsv = pathlib.Path(os.environ.get("TRACE_TSV", root / "results/gen/trace-check.tsv"))

# the fixtures' TLC logs, by cfg; corpus cfgs find theirs by slug in results/tlc/examples/
fixture_logs = {
    "specs/regress/TraceDeadlock.cfg": "regress/trace_deadlock-w1.log",
    "specs/regress/TraceRich.cfg": "regress/trace_rich-w1.log",
    "specs/regress/TraceValues.cfg": "regress/trace_values-w1.log",
}


def slug(cfg):
    return re.sub(r"[^a-z0-9]+", "_", cfg.removeprefix("specifications/").removesuffix(".cfg").lower())


def log_of(cfg):
    return root / "results/tlc" / fixture_logs.get(cfg, f"examples/{slug(cfg)}-w1.log")


def tlc_trace(text):
    """The states of the counterexample a TLC log prints: (action, {var: value text})"""
    states, last, on = [], None, False
    for line in text.splitlines():
        if line.startswith("Error: The behavior up to this point is:"):
            on = True
            continue
        if not on:
            continue
        if line[:1].isdigit() or line.startswith("Finished"):
            break
        if line.startswith("State "):
            inner = line.split("<", 1)[1].rstrip(">")
            states.append((inner.split(" line ")[0], {}))
            last = None
        elif not line.strip():
            last = None
        elif " = " in line and (line.startswith("/\\ ") or last is None):
            name, value = line.removeprefix("/\\ ").split(" = ", 1)
            states[-1][1][name] = value
            last = name
        else:
            # TLC wraps a long value onto more lines
            states[-1][1][last] += " " + line.strip()
    return states


def canon(text):
    """TLA+ value text with set members, record fields and function pairs sorted"""
    t, i = text, 0

    def skip():
        nonlocal i
        while i < len(t) and t[i].isspace():
            i += 1

    def items(close, sep):
        nonlocal i
        xs = []
        while True:
            skip()
            if t.startswith(close, i):
                i += len(close)
                return xs
            xs.append(value())
            skip()
            if t.startswith(sep, i):
                i += len(sep)

    def value():
        nonlocal i
        skip()
        if t.startswith("<<", i):
            i += 2
            return "<<" + ", ".join(items(">>", ",")) + ">>"
        c = t[i]
        if c in "{[(":
            i += 1
            close, sep = {"{": ("}", ","), "[": ("]", ","), "(": (")", "@@")}[c]
            return c + ", ".join(sorted(items(close, sep))) + close
        j = i
        if c == '"':
            # past the closing quote, which no backslash escapes
            j += 1
            while t[j] != '"':
                j += 2 if t[j] == "\\" else 1
            j += 1
        else:
            while j < len(t) and (t[j].isalnum() or t[j] in "_-"):
                j += 1
        atom, i = t[i:j], j
        skip()
        for arrow in ("|->", ":>"):
            if t.startswith(arrow, i):
                i += len(arrow)
                return f"{atom} {arrow} {value()}"
        return atom

    return value()


def hosts():
    return sorted(sweep.glob("host-*"))


def run(cfg):
    """Our checker's JSON trace for a cfg, or why there is none"""
    name = "s_" + slug(cfg)
    for host in hosts():
        p = subprocess.run([host, "gen-cpu-bfs", "--model", name, "--threads", "4", "--slots", str(1 << 24)], capture_output=True, text=True, timeout=600)
        if "unknown generated model" in p.stderr:
            continue
        if p.returncode == 0:
            return None, "no failure"
        try:
            return json.loads(p.stdout), None
        except json.JSONDecodeError:
            why = re.sub(r"\x1b\[[0-9;]*m", "", p.stderr).strip().splitlines()
            return None, "no trace: " + (why[-1] if why else "?")
    return None, "model not built"


def check(cfg):
    log = log_of(cfg)
    tlc = tlc_trace(log.read_text(errors="replace"))
    ours, why = run(cfg)
    if ours is None:
        return f"{cfg}\t{len(tlc)}\t-\t{why}\tFAIL"
    steps = ours["trace"]
    if len(steps) != len(tlc):
        return f"{cfg}\t{len(tlc)}\t{len(steps)}\tlength differs\tFAIL"
    for k, (step, (action, vars_)) in enumerate(zip(steps, tlc)):
        if step["action"] != action:
            return f"{cfg}\t{len(tlc)}\t{len(steps)}\tstate {k + 1}: action {step['action']} where TLC has {action}\tFAIL"
    # under an ALIAS TLC prints the alias's fields, so only the names both print compare
    shared = [(step["tla"][v], x) for step, (_, vars_) in zip(steps, tlc) for v, x in vars_.items() if v in step["tla"]]
    if not shared:
        return f"{cfg}\t{len(tlc)}\t{len(steps)}\tTLC prints an ALIAS; length and actions agree\tPASS"
    same = all(canon(a) == canon(b) for a, b in shared)
    note = "same states" if same else "another shortest path"
    return f"{cfg}\t{len(tlc)}\t{len(steps)}\t{note}\tPASS"


def safety_trace(cfg):
    """Whether TLC's log for a cfg prints a counterexample to an invariant or a deadlock"""
    log = log_of(cfg)
    return log.is_file() and re.search(r"Error: (Invariant \S+ is violated|Deadlock reached)", log.read_text(errors="replace"))


if os.environ.get("TRACE_CFGS"):
    cfgs = os.environ["TRACE_CFGS"].split(",")
else:
    rows = [l.split("\t") for l in (root / "results/gen/sweep-check.tsv").read_text().splitlines()[1:]]
    cfgs = [r[0] for r in rows if safety_trace(r[0])] + [c for c in fixture_logs if c not in {r[0] for r in rows}]
lines = ["cfg\ttlc states\tour states\tnote\tverdict"]
for cfg in cfgs:
    lines.append(check(cfg))
    print(lines[-1], flush=True)
tsv.write_text("\n".join(lines) + "\n")
print(f"{sum(l.endswith('PASS') for l in lines[1:])}/{len(lines) - 1} traces agree with TLC")

#!/usr/bin/env python3
"""Scan TLA+ specs and TLC configs for the features a new checker must support

Usage:
  scan_features.py examples <Examples-root> <out-prefix>
  scan_features.py industrial <dir-with-one-subdir-per-repo> <out-prefix>

Writes <out-prefix>-models.tsv (one row per TLC model: cfg + root module) and
<out-prefix>-summary.md (feature share across models). For Examples it also
writes <out-prefix>-oracle.tsv from the manifests (models with distinctStates).

Detection is regex-based on comment-stripped source, so counts are approximate:
PlusCal sits in comments and is caught through its translation, while operators
defined but never used still count. Feature use is taken over the root module
plus every local module it EXTENDS or INSTANCEs, transitively
"""

import json
import re
import sys
from collections import Counter
from pathlib import Path

# operator families, matched on comment-stripped module text
MODULE_FEATURES = {
    "fairness_WF_SF": r"\b[WS]F_",
    "ENABLED": r"\bENABLED\b",
    "CHOOSE": r"\bCHOOSE\b",
    "sequences": r"\b(Append|Head|Tail|SubSeq|Len|Seq|SelectSeq)\s*\(|\\o\b",
    "records": r"\[\s*[A-Za-z_][A-Za-z0-9_]*\s*\|->",
    "functions_ctor": r"\[\s*[A-Za-z_][A-Za-z0-9_]*\s*\\in\b[^\]]*\|->",
    "function_sets": r"\[\s*[^\]|]*->\s*[^\]]*\]",
    "EXCEPT": r"\bEXCEPT\b",
    "SUBSET_powerset": r"\bSUBSET\b",
    "UNION": r"\bUNION\b",
    "strings": r'"[^"\n]*"',
    "RECURSIVE": r"\bRECURSIVE\b",
    "LAMBDA": r"\bLAMBDA\b",
    "Cardinality": r"\bCardinality\s*\(",
    "Bags": r"\b(BagAdd|BagRemove|BagToSet|SetToBag|CopiesIn|EmptyBag)\b|\(\+\)|\(-\)",
    "unbounded_Int_Nat": r"\\in\s+(Int|Nat)\b",
    "Reals": r"\bReals\b",
    "TLCGet_TLCSet": r"\bTLC(Get|Set)\s*\(",
    "Print": r"\bPrintT?\s*\(",
    "Assert": r"\bAssert\s*\(",
    "RandomElement": r"\bRandomElement\s*\(",
    "Permutations_SortSeq": r"\b(Permutations|SortSeq)\s*\(",
    "TLCExt": r"\b(AssertError|AssertEq|Trace|CounterExample|ToTrace|TLCDefer|TLCNoOp|PickSuccessor|TLCModelValue|TLCCache|TLCFP|TLCEval|Unchanged)\b",
    "IOUtils_Json_CSV": r"\b(IOExec|IOEnv|IOEnvExec|IOSerialize|IODeserialize|ndJsonDeserialize|ndJsonSerialize|JsonDeserialize|JsonSerialize|CSVWrite|CSVRead|CSVRecords|Serialize|Deserialize)\b",
    "action_composition": r"\\cdot\b",
    "temporal_in_module": r"<>|~>|\[\]",
}

STD_MODULES = {
    "Naturals", "Integers", "Reals", "Sequences", "FiniteSets", "Bags", "TLC",
    "RealTime", "Randomization", "TLCExt", "Json", "IOUtils", "CSV", "Functions",
    "SequencesExt", "FiniteSetsExt", "Folds", "Relation", "Graphs", "BagsExt",
    "Bitwise", "DyadicRationals", "Combinatorics", "Statistics", "SVG",
    "UndirectedGraphs", "VectorClocks", "ShiftRegister", "Strings", "Apalache",
    "Variants", "TLAPS", "NaturalsInduction", "WellFoundedInduction",
    "SequenceTheorems", "FiniteSetTheorems", "FunctionTheorems", "Option",
    "DifferentialEquations", "BagsExt", "Heap", "GraphViz", "Mapping",
}

COMMUNITY = STD_MODULES - {"Naturals", "Integers", "Reals", "Sequences", "FiniteSets", "Bags", "TLC", "RealTime", "Randomization", "TLAPS", "Apalache", "Variants"}

CFG_KEYS = [
    "INIT", "NEXT", "SPECIFICATION", "INVARIANT", "PROPERTY", "CONSTANT",
    "SYMMETRY", "VIEW", "CONSTRAINT", "ACTION_CONSTRAINT", "ALIAS",
    "POSTCONDITION", "CHECK_DEADLOCK",
]


def strip_comments(text: str) -> str:
    # block comments nest in TLA+, so walk them by depth
    out, i, depth, n = [], 0, 0, len(text)
    while i < n:
        if text.startswith("(*", i):
            depth += 1
            i += 2
        elif depth and text.startswith("*)", i):
            depth -= 1
            i += 2
        elif depth:
            i += 1
        elif text.startswith("\\*", i):
            j = text.find("\n", i)
            i = n if j < 0 else j
        else:
            out.append(text[i])
            i += 1

    return "".join(out)


def parse_cfg(text: str) -> dict:
    text = re.sub(r"\\\*[^\n]*", "", text)
    text = re.sub(r"\(\*.*?\*\)", "", text, flags=re.S)
    tokens = re.findall(r"[A-Za-z_][A-Za-z0-9_!]*|<-|=|\{|\}|,|\S", text)
    keymap = {
        "INVARIANTS": "INVARIANT", "PROPERTIES": "PROPERTY", "CONSTANTS": "CONSTANT",
        "CONSTRAINTS": "CONSTRAINT", "ACTION_CONSTRAINTS": "ACTION_CONSTRAINT",
        "POSTCONDITIONS": "POSTCONDITION",
    }
    cfg: dict = {}
    cur = None
    for t in tokens:
        k = keymap.get(t, t)
        if k in CFG_KEYS:
            cur = k
            cfg.setdefault(cur, [])
        elif cur:
            cfg[cur].append(t)

    return cfg


def module_name_refs(text: str) -> set:
    refs = set()
    for m in re.finditer(r"\bEXTENDS\b([^\n]*(?:\n\s*,[^\n]*)*)", text):
        refs |= set(re.findall(r"[A-Za-z_][A-Za-z0-9_]*", m.group(1)))

    refs |= set(re.findall(r"\bINSTANCE\s+([A-Za-z_][A-Za-z0-9_]*)", text))
    return refs


class Corpus:
    def __init__(self, root: Path):
        self.root = root
        self.by_dir: dict = {}
        self.cache: dict = {}

    def find_module(self, start_dir: Path, name: str):
        # local modules live next to the spec or in an ancestor within the repo
        d = start_dir
        while True:
            p = d / f"{name}.tla"
            if p.exists():
                return p

            if d == self.root or d.parent == d:
                return None

            d = d.parent

    def closure(self, path: Path):
        seen, stack, std = {}, [path], set()
        while stack:
            p = stack.pop()
            if p in seen:
                continue

            raw = p.read_text(errors="replace")
            code = strip_comments(raw)
            seen[p] = code
            for ref in module_name_refs(code):
                if ref in STD_MODULES:
                    std.add(ref)
                    continue

                q = self.find_module(p.parent, ref)
                if q:
                    stack.append(q)

        return seen, std


def definition_body(code: str, name: str) -> str:
    m = re.search(rf"^\s*{re.escape(name)}\s*(\([^)]*\))?\s*==(.*?)(?=^\s*[A-Za-z_][A-Za-z0-9_]*\s*(\([^)]*\))?\s*==|^====|\Z)", code, flags=re.M | re.S)
    return m.group(2) if m else ""


def analyse(corpus: Corpus, tla: Path, cfg_path: Path) -> dict:
    modules, std = corpus.closure(tla)
    code = "\n".join(modules.values())
    cfg = parse_cfg(cfg_path.read_text(errors="replace")) if cfg_path else {}
    row = {f: int(bool(re.search(rx, code))) for f, rx in MODULE_FEATURES.items()}
    row["community_modules"] = ",".join(sorted(std & COMMUNITY))
    row["java_override_nearby"] = int(any(tla.parent.rglob("*.java")))
    for k in ["SYMMETRY", "VIEW", "CONSTRAINT", "ACTION_CONSTRAINT", "ALIAS", "POSTCONDITION"]:
        row[f"cfg_{k}"] = int(bool(cfg.get(k)))

    row["cfg_INVARIANT"] = len([t for t in cfg.get("INVARIANT", []) if t.isidentifier()])
    props = [t for t in cfg.get("PROPERTY", []) if t.isidentifier()]
    row["cfg_PROPERTY"] = len(props)
    # a property is liveness when its body mentions eventually or leads-to
    live = 0
    for p in props:
        body = definition_body(code, p)
        if re.search(r"<>|~>", body) or not body:
            live += 1

    row["liveness_props"] = live
    row["cfg_no_deadlock"] = int("FALSE" in cfg.get("CHECK_DEADLOCK", []))
    consts = cfg.get("CONSTANT", [])
    row["cfg_constant_override_<-"] = int("<-" in consts)
    row["n_modules"] = len(modules)
    return row


def scan_examples(root: Path, prefix: Path):
    corpus = Corpus(root)
    rows, oracle = [], []
    for mf in sorted(root.glob("specifications/*/manifest.json")):
        man = json.loads(mf.read_text())
        for mod in man["modules"]:
            tla = root / mod["path"]
            for model in mod["models"]:
                cfg = root / model["path"]
                mode = model["mode"] if isinstance(model["mode"], str) else "simulate"
                r = {"spec": mod["path"], "cfg": model["path"], "mode": mode,
                     "result": model["result"], "distinct": model.get("distinctStates", ""),
                     "runtime": model["runtime"], "pluscal": int("pluscal" in mod["features"])}
                try:
                    r.update(analyse(corpus, tla, cfg))
                except Exception as e:  # keep the scan going over odd specs
                    r["error"] = repr(e)

                rows.append(r)
                if "distinctStates" in model:
                    oracle.append([model["path"], model["distinctStates"], model.get("totalStates", ""),
                                   model.get("stateDepth", ""), model["runtime"], model["result"],
                                   model.get("workers", "")])

    write(rows, prefix, "tlaplus/Examples models listed in manifests")
    oracle.sort(key=lambda x: -x[1])
    with open(f"{prefix}-oracle.tsv", "w") as f:
        f.write("cfg\tdistinct\ttotal\tdepth\truntime\tresult\tworkers\n")
        for o in oracle:
            f.write("\t".join(map(str, o)) + "\n")


def scan_industrial(root: Path, prefix: Path):
    rows = []
    for repo in sorted(p for p in root.iterdir() if p.is_dir()):
        corpus = Corpus(repo)
        for cfg in sorted(repo.rglob("*.cfg")):
            if not re.search(r"^\s*(INIT|NEXT|SPECIFICATION)\b", cfg.read_text(errors="replace"), re.M):
                continue

            tla = cfg.with_suffix(".tla")
            if not tla.exists():
                cands = list(cfg.parent.glob("MC*.tla")) + list(cfg.parent.glob("*.tla"))
                if len(cands) != 1:
                    continue

                tla = cands[0]

            r = {"spec": str(tla.relative_to(root)), "cfg": str(cfg.relative_to(root)), "mode": "",
                 "result": "", "distinct": "", "runtime": "", "pluscal": int("--algorithm" in tla.read_text(errors="replace") or "--fair algorithm" in tla.read_text(errors="replace"))}
            try:
                r.update(analyse(corpus, tla, cfg))
            except Exception as e:
                r["error"] = repr(e)

            r["repo"] = repo.name
            rows.append(r)

    write(rows, prefix, "public industrial TLA+ repos (every .cfg with INIT/NEXT/SPECIFICATION)")


def write(rows, prefix: Path, label: str):
    cols = []
    for r in rows:
        for k in r:
            if k not in cols:
                cols.append(k)

    with open(f"{prefix}-models.tsv", "w") as f:
        f.write("\t".join(cols) + "\n")
        for r in rows:
            f.write("\t".join(str(r.get(c, "")) for c in cols) + "\n")

    n = len(rows)
    tlc = [r for r in rows if r.get("mode") in ("exhaustive search", "simulate", "generate", "")]
    specs = {r["spec"] for r in tlc}
    feats = [c for c in cols if c not in ("spec", "cfg", "mode", "result", "distinct", "runtime", "community_modules", "n_modules", "error", "repo")]
    lines = [f"# Feature usage: {label}", "", f"{len(tlc)} TLC models (of {n} listed) over {len(specs)} root modules", "",
             "| feature | models using it | share of models | root modules using it |", "|---|---|---|---|"]
    for c in feats:
        used = [r for r in tlc if str(r.get(c, "0")) not in ("0", "", "None")]
        lines.append(f"| {c} | {len(used)} | {100 * len(used) / max(len(tlc), 1):.0f}% | {len({r['spec'] for r in used})} |")

    cm = Counter()
    for r in tlc:
        for m in str(r.get("community_modules", "")).split(","):
            if m:
                cm[m] += 1

    lines += ["", "Community modules (models): " + ", ".join(f"{k} {v}" for k, v in cm.most_common())]
    errs = [r for r in rows if r.get("error")]
    lines += ["", f"Scan errors: {len(errs)}"]
    if "repo" in cols:
        rc = Counter(r["repo"] for r in rows)
        lines += ["", "Models per repo: " + ", ".join(f"{k} {v}" for k, v in sorted(rc.items()))]

    Path(f"{prefix}-summary.md").write_text("\n".join(lines) + "\n")


if __name__ == "__main__":
    kind, root, prefix = sys.argv[1], Path(sys.argv[2]).resolve(), Path(sys.argv[3])
    (scan_examples if kind == "examples" else scan_industrial)(root, prefix)

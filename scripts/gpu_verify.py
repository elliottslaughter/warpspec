#!/usr/bin/env python3
"""The GPU verification pass for the corpus models tla-gpu-gen lowers, in two halves so that
no rented GPU time is spent compiling

  scripts/gpu_verify.py build   on a CPU box, from a clean checkout of HEAD
  scripts/gpu_verify.py run     on the GPU box, inside the unpacked bundle

`build` reads results/gen/sweep-check.tsv and takes every corpus model and regression fixture
whose CPU run agreed with TLC and whose generated code is at most GPU_VERIFY_MAX_BYTES (1 MB),
listing the larger ones in skipped.txt. It generates them from a `git archive` of HEAD, adds their
kernels to kernels/src/lib.rs there, builds the PTX for GPU_VERIFY_ARCH (sm_120 by default;
sm_89 also runs on an L40S or an H100) with scripts/build-ptx.sh (so
cargo-oxide must be at the pin) and a host binary with every model/gen model plus those, and
packs the binary, the source tree and expected.tsv into GPU_VERIFY_OUT
(~/.cache/tla-gpu/gpu-verify) and gpu-verify.tgz next to it.

`run` checks each corpus model on the GPU against TLC's outcome and counts, then runs the
regression phases of scripts/gpu-run.sh (gencheck, kvs, sym, genpc) with the same binary.
It writes results/verify.tsv in the bundle and exits non-zero on any disagreement"""
import json, os, pathlib, re, shutil, subprocess, sys

here = pathlib.Path(__file__).resolve().parent.parent
home = pathlib.Path.home()


def slug(cfg):
    return re.sub(r"[^a-z0-9]+", "_", cfg.removeprefix("specifications/").removesuffix(".cfg").lower())


def build():
    out = pathlib.Path(os.environ.get("GPU_VERIFY_OUT", home / ".cache/tla-gpu/gpu-verify"))
    gen = home / ".cache/tla-gpu/target-gen/release/tla-gpu-gen"
    lib = here / "third_party/CommunityModules/modules"
    ex = here / "corpus/examples"
    # only ever delete a directory this script made
    if out.exists():
        if not (out / ".gpu-verify-bundle").is_file():
            sys.exit(f"{out} exists and is not a bundle this script wrote; remove it or set GPU_VERIFY_OUT")
        shutil.rmtree(out)
    src = out / "src"
    src.mkdir(parents=True)
    (out / ".gpu-verify-bundle").write_text("")
    # the committed tree, so the bundle matches a commit
    subprocess.run(f"git -C {here} archive HEAD | tar -x -C {src}", shell=True, check=True)
    subprocess.run(["cargo", "build", "-q", "--release"], cwd=src / "gen",
                   env={**os.environ, "CARGO_TARGET_DIR": str(home / ".cache/tla-gpu/target-gen")}, check=True)

    manifest = {}
    regress = here / "specs/regress/manifest.json"
    for base, man in [(ex, m) for m in ex.glob("specifications/*/manifest.json")] + [(here, regress)]:
        for m in json.loads(man.read_text()).get("modules", []):
            for model in m.get("models", []):
                manifest[model["path"]] = (base / m["path"], base / model["path"])

    rows = [l.split("\t") for l in (here / "results/gen/sweep-check.tsv").read_text().splitlines()[1:]]
    vdir = src / "model/verify"
    vdir.mkdir(parents=True)
    picked, skipped = [], []
    max_bytes = int(os.environ.get("GPU_VERIFY_MAX_BYTES", "1000000"))
    arch = os.environ.get("GPU_VERIFY_ARCH", "sm_120")
    if not re.fullmatch(r"sm_\d+", arch):
        sys.exit(f"GPU_VERIFY_ARCH must look like sm_89, not {arch!r}")
    for cfg, name, exp, got, verdict in rows:
        if not verdict.startswith("PASS"):
            continue
        spec, cfg_path = manifest[cfg]
        bits = "8" if "--int-bits 8" in verdict else "5"
        p = subprocess.run([gen, spec.name, str(cfg_path), str(vdir / f"{name}.rs"), "--lib", str(lib),
                            "--skip-liveness", "--int-bits", bits], cwd=spec.parent, capture_output=True, text=True)
        if p.returncode != 0:
            sys.exit(f"{cfg}: the generator now refuses it: {(p.stdout + p.stderr).strip().splitlines()[-1:]}")
        if (vdir / f"{name}.rs").stat().st_size > max_bytes:
            # cuda-oxide takes tens of minutes on the largest generated models
            (vdir / f"{name}.rs").unlink()
            skipped.append(cfg)
            continue
        exp = re.sub(r" \[.*\]$", "", exp)
        # a manifest without counts: hold the GPU to the CPU run's counts instead
        if "?" in exp and got.startswith("success"):
            exp = got
        picked.append((name, cfg, exp))

    regress_models = sorted(p.stem for p in (src / "model/gen").glob("*.rs"))
    with (vdir / "models.rs").open("w") as f:
        f.write("// written by scripts/gpu_verify.py\nmodels! {\n")
        for n in regress_models:
            f.write(f'    {n} => "{src}/model/gen/{n}.rs",\n')
        for n, _, _ in picked:
            f.write(f'    {n} => "{vdir}/{n}.rs",\n')
        f.write("}\n")
    with (src / "kernels/src/lib.rs").open("a") as f:
        f.write("\n// corpus models for the GPU verification pass, added by scripts/gpu_verify.py\ngen_kernels! {\n")
        for n, _, _ in picked:
            f.write(f'    {n} => "{vdir}/{n}.rs": {n}_seed, {n}_expand, {n}_expand_inline, {n}_filter, {n}_vinsert;\n')
        f.write("}\n")
    (out / "skipped.txt").write_text("".join(f"{c}\n" for c in skipped))
    (out / "expected.tsv").write_text("model\tcfg\texpected\n" + "".join(f"{n}\t{c}\t{e}\n" for n, c, e in picked))

    # a build-dir in cargo's config would share one lock with every other build of these crates
    env = {**os.environ, "TLAGPU_TARGET": str(home / ".cache/tla-gpu/target-verify"),
           "CARGO_BUILD_BUILD_DIR": str(home / ".cache/tla-gpu/target-verify/build")}
    subprocess.run(["bash", str(src / "scripts/build-ptx.sh"), arch], env=env, check=True)
    if arch != "sm_120":
        # the host embeds kernels/ptx/tla_gpu.sm_120.ptx; PTX built for an older arch also JITs
        # forward onto newer GPUs, so one sm_89 bundle runs on an L40S, an H100 or a 5090
        shutil.copy(src / f"kernels/ptx/tla_gpu.{arch}.ptx", src / "kernels/ptx/tla_gpu.sm_120.ptx")
    (out / "arch.txt").write_text(f"{arch}\n")
    env = {**os.environ, "CARGO_TARGET_DIR": str(home / ".cache/tla-gpu/target-verify-host"),
           "CARGO_BUILD_BUILD_DIR": str(home / ".cache/tla-gpu/target-verify-host/build"),
           "CARGO_PROFILE_RELEASE_DEBUG": "0", "RUST_MIN_STACK": str(256 << 20),
           "TLA_SWEEP_MODELS": str(vdir / "models.rs")}
    subprocess.run(["cargo", "build", "-q", "--release", "--features", "gpu,sweep"], cwd=src / "host", env=env, check=True)
    shutil.copy(home / ".cache/tla-gpu/target-verify-host/release/tla-gpu-host", out / "tla-gpu-host")
    shutil.copy(__file__, out / "gpu_verify.py")
    # the model paths in models.rs, for a rebuild on a box where the binary will not start
    (out / "src-prefix.txt").write_text(f"{src}\n")
    subprocess.run(["tar", "-C", str(out.parent), "-czf", str(out.parent / "gpu-verify.tgz"), out.name], check=True)
    print(f"{len(picked)} corpus models and fixtures, and {len(regress_models)} regression models; bundle {out.parent / 'gpu-verify.tgz'}")


def run():
    b = pathlib.Path(__file__).resolve().parent
    binp = b / "tla-gpu-host"
    if subprocess.run([binp, "help"], capture_output=True).returncode != 0:
        # an older glibc than the build box's: rebuild from the bundled source and PTX, which
        # needs only stable Rust, not cargo-oxide
        old = (b / "src-prefix.txt").read_text().strip()
        models = b / "src/model/verify/models.rs"
        models.write_text(models.read_text().replace(old, str(b / "src")))
        env = {**os.environ, "CARGO_TARGET_DIR": str(b / "target"), "CARGO_BUILD_BUILD_DIR": str(b / "target/build"), "CARGO_PROFILE_RELEASE_DEBUG": "0",
               "RUST_MIN_STACK": str(256 << 20), "TLA_SWEEP_MODELS": str(models)}
        subprocess.run(["cargo", "build", "-q", "--release", "--features", "gpu,sweep"], cwd=b / "src/host", env=env, check=True)
        binp = b / "target/release/tla-gpu-host"
    subprocess.run(["nvidia-smi", "--query-gpu=name,driver_version,memory.total", "--format=csv"])
    rows = [l.split("\t") for l in (b / "expected.tsv").read_text().splitlines()[1:]]
    lines, bad = ["model\tcfg\texpected\tgot\tverdict\tseconds"], 0
    for name, cfg, exp in rows:
        got = None
        for slots, frontier in ((1 << 24, 1 << 22), (1 << 28, 1 << 25)):
            p = subprocess.run([binp, "gen-gpu-bfs", "--model", name, "--slots", str(slots), "--frontier", str(frontier)],
                               capture_output=True, text=True)
            text = re.sub(r"\x1b\[[0-9;]*m", "", p.stdout + p.stderr)
            # a successful run's JSON also says "frontier"; retry only a run that filled up
            if p.returncode == 0 or ("table full" not in text and "frontier" not in text.lower()):
                break
        secs = ""
        if p.returncode == 0:
            r = json.loads(p.stdout)
            got, secs = f"success {r['distinct']}/{r['generated_all']}/{r['depth']}", f"{r['seconds']:.3f}"
        else:
            m = re.search(r"checker error: (.+)", text)
            got = m.group(1).strip() if m else "crash: " + text.strip()[-160:].replace("\n", " ")
        if exp.startswith("success"):
            ok = got == exp
        elif exp.startswith("safety failure: "):
            # the invariant TLC names, and no other error, such as a full table
            ok = got == "invariant violated: " + exp.removeprefix("safety failure: ")
        elif exp.startswith("evaluation error: "):
            ok = got == "error evaluating invariant " + exp.removeprefix("evaluation error: ")
        elif exp == "evaluation error":
            ok = got == "encoding overflow" or got.startswith("error evaluating invariant ")
        elif exp == "safety failure":
            ok = got.startswith("invariant violated: ") and ", " not in got
        else:
            ok = got == {"deadlock failure": "deadlock"}.get(exp, exp)
        bad += not ok
        lines.append(f"{name}\t{cfg}\t{exp}\t{got}\t{'PASS' if ok else 'FAIL'}\t{secs}")
        print(lines[-1], flush=True)
    (b / "results").mkdir(exist_ok=True)
    (b / "results/verify.tsv").write_text("\n".join(lines) + "\n")
    print(f"{len(rows) - bad}/{len(rows)} corpus models and fixtures agree with TLC on the GPU")
    # the regression gates, with this binary
    env = {**os.environ, "TLAGPU_BIN": str(binp)}
    reg = subprocess.run(["bash", str(b / "src/scripts/gpu-run.sh"), "verify", "gencheck,kvs,sym,genpc"], cwd=b / "src", env=env)
    sys.exit(1 if bad or reg.returncode else 0)


if __name__ == "__main__":
    {"build": build, "run": run}[sys.argv[1] if len(sys.argv) > 1 else ""]()

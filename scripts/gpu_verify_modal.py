"""Runs the GPU verification bundle (cargo xtask verify gpu-build --arch sm_89) on one Modal
L40S and copies its results back

  [GPU_VERIFY_BUNDLE=~/.cache/tla-gpu/gpu-verify.tgz] modal run scripts/gpu_verify_modal.py [--out results/gpu/modal-l40s] [--sanitizers memcheck]
  (or cargo xtask verify gpu-modal [--bundle ...] [--out ...] [--sanitizers ...])

--sanitizers (default: GPU_SANITIZERS, else every tool) becomes the container's GPU_SANITIZERS,
the compute-sanitizer tools the regression gates run the host under

The container is a stock CUDA devel image: the bundled host and xtask runner need glibc 2.34
or newer, and the regression gates call compute-sanitizer. Modal supplies the driver; the
bundle carries prebuilt binaries and PTX, so the container needs no Rust toolchain. The function's timeout
bounds the billed GPU time, and the regression gates get whatever the corpus pass leaves of
GATE_BUDGET, so a slow run still returns the corpus results"""
import io, os, pathlib, signal, subprocess, sys, tarfile, time

import modal

GPU = "L40S"
TIMEOUT = 20 * 60
GATE_BUDGET = 17 * 60

bundle = pathlib.Path(os.environ.get("GPU_VERIFY_BUNDLE", pathlib.Path.home() / ".cache/tla-gpu/gpu-verify.tgz"))
image = (
    # Modal runs the function on its own Python; the bundle's xtask runner needs nothing else
    modal.Image.from_registry("nvidia/cuda:12.8.1-devel-ubuntu24.04", add_python="3.12")
    .add_local_file(bundle, "/root/gpu-verify.tgz")
)
app = modal.App("tla-gpu-verify", image=image)


@app.function(gpu=GPU, timeout=TIMEOUT)
def verify(sanitizers: str) -> tuple[int, bytes, str]:
    start = time.monotonic()
    root = pathlib.Path("/root/bundle")
    root.mkdir()
    subprocess.run(["tar", "-xzf", "/root/gpu-verify.tgz", "-C", str(root)], check=True)
    # the archive's top directory is named for gpu-build's --out, so find it by its marker
    b = next(m.parent for m in root.glob("*/.gpu-verify-bundle"))
    # each model run JITs its shard's PTX module, so keep the JIT result for later processes
    env = {**os.environ, "CUDA_CACHE_MAXSIZE": str(4 << 30), "CUDA_CACHE_PATH": "/root/.nv-cache"}
    # an empty list leaves gpu-run's default, every tool
    if sanitizers:
        env["GPU_SANITIZERS"] = sanitizers
    # xtask verify gpu-run does the corpus pass, then the gates; bound the whole of it
    left = GATE_BUDGET - (time.monotonic() - start)
    # its own process group, so a timeout also stops the host runs, which would hold the pipe open
    p = subprocess.Popen([str(b / "xtask"), "verify", "gpu-run", "--bundle", str(b)], cwd=b, env=env, text=True,
                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT, start_new_session=True)
    try:
        text, _ = p.communicate(timeout=left)
    except subprocess.TimeoutExpired:
        os.killpg(p.pid, signal.SIGKILL)
        text, _ = p.communicate()
        text += f"\nstopped after {left:.0f} s\n"
    log = text + f"\nexit {p.returncode}, {time.monotonic() - start:.0f} s in the container\n"
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as t:
        for d in [b / "results", b / "src/results/gpu/verify"]:
            if d.exists():
                t.add(d, arcname=d.relative_to(b))
    return p.returncode, buf.getvalue(), log


@app.local_entrypoint()
def main(out: str = "results/gpu/modal-l40s", sanitizers: str = os.environ.get("GPU_SANITIZERS", "")):
    code, blob, log = verify.remote(sanitizers)
    o = pathlib.Path(out)
    o.mkdir(parents=True, exist_ok=True)
    (o / "run.log").write_text(log)
    with tarfile.open(fileobj=io.BytesIO(blob)) as t:
        t.extractall(o, filter="data")
    print(log[-4000:])
    print(f"xtask verify gpu-run exited {code}; results in {o}")
    # a failed or stopped run fails `modal run`, and so `cargo xtask verify gpu-modal`
    if code != 0:
        sys.exit(1)

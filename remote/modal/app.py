"""warpspec-remote: the Modal GPU backend of `warpspec check --remote`

  cd remote/modal && modal deploy app.py

Four functions, each with only what it needs:

- `api` (ASGI web app): checks the bearer token from the `warpspec-remote-auth` Secret, parses
  the request and spawns `check_job`. The only function holding a secret.
- `check_job` (CPU): looks the build up in the content-addressed Volume cache, calls `build_model`
  on a miss, stores the result, and calls the GPU function for the tier. The only function
  with the Volume mounted.
- `build_model` (CPU, 8 cores): runs the generator, cuda-oxide and the host build on the user's spec.
- `run_l40s` / `run_h100` (GPU): run the binary.
- `prune_cache` (daily): keeps the Volume cache under its age and size limits.

`build_model` and the GPU functions handle user input, so they get no secret, no Volume, no network
and no Modal API access, and each container serves one input and is then thrown away, so nothing a
check leaves behind can reach the next one. Their results reach `check_job` as plain data (CBOR,
`allow_pickle=False`), which `check_job` parses, so code a spec manages to run there can't run code in
`check_job` by returning a pickle. See remote/SECURITY.md"""

from __future__ import annotations

import hashlib
import os
import pathlib
import subprocess
import tempfile

import modal

from warpspec_remote import pipeline
from warpspec_remote.protocol import CheckRequest, CheckResponse, Options

LOCAL = modal.is_local()
# Modal runs this file as /root/app.py, so the checkout exists only where the app is deployed from;
# image definitions are lazy, so containers never read the placeholder
REPO = pathlib.Path(__file__).resolve().parents[2] if LOCAL else pathlib.Path("/")
COMMUNITY_MODULES = REPO / "third_party/CommunityModules/modules"
LAYOUT = pipeline.Layout()
LIMITS = pipeline.Limits()
CACHE_MOUNT = "/cache"
# the Volume cache's bounds, enforced daily by prune_cache: a built model is about 12 MB
CACHE_MAX_BYTES = 20 << 30
CACHE_MAX_AGE_S = 14 * 86400
# how long POST /v1/check waits before answering 202, under the 150 s Modal allows a web request
SYNC_WAIT_S = 110
# the versions of remote/modal/uv.lock
PYDANTIC = "pydantic==2.14.4"
FASTAPI = "fastapi[standard]==0.165.0"
# what makes a build differ, so a deploy never reuses another deploy's cache entries
VERSION_PATHS = ["Cargo.toml", "Cargo.lock", "gen", "host", "kernels", "model", "xtask", "remote/modal"]


def _deploy_version() -> str:
    """The fingerprint every cache key includes: the checkout's revision, `-dirty` when a path a
    build depends on has uncommitted changes, and a hash of the CommunityModules the image copies.
    Computed where the app is deployed from and baked into every image; a container without it
    refuses to start rather than share cache entries across versions"""
    if not LOCAL:
        return os.environ["WARPSPEC_GENERATOR_VERSION"]

    def git(*args: str) -> str:
        return subprocess.run(["git", "-C", str(REPO), *args], capture_output=True, text=True, check=True).stdout

    rev = git("rev-parse", "HEAD").strip()
    dirty = "-dirty" if git("status", "--porcelain", "--", *VERSION_PATHS).strip() else ""
    modules = hashlib.sha256()
    for f in sorted(COMMUNITY_MODULES.rglob("*")):
        if f.is_file():
            modules.update(f.relative_to(COMMUNITY_MODULES).as_posix().encode() + b"\0" + f.read_bytes() + b"\0")
    return f"{rev}{dirty}+cm.{modules.hexdigest()[:16]}"


GENERATOR_VERSION = _deploy_version()
VERSION_ENV = {"WARPSPEC_GENERATOR_VERSION": GENERATOR_VERSION}
SRC = str(LAYOUT.src)
PATH = "/root/.cargo/bin:/usr/local/cuda/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
IGNORE = ["target", "**/target", "**/__pycache__"]

# the toolchains `cargo xtask build env` describes: CUDA 12.8, LLVM 21, Rust 1.99.1 for cuda-oxide
# at the pinned NVIDIA/cuda-rust revision (`xtask build install-oxide`), and stable Rust for the
# generator, the host and xtask itself
build_image = (
    modal.Image.from_registry("nvidia/cuda:12.8.1-devel-ubuntu24.04", add_python="3.12")
    .env(
        {
            "DEBIAN_FRONTEND": "noninteractive",
            "PATH": PATH,
            "HOME": "/root",
            "RUSTUP_HOME": "/root/.rustup",
            "CUDA_HOME": "/usr/local/cuda",
            "LIBCLANG_PATH": "/usr/lib/llvm-21/lib",
        }
    )
    .apt_install(
        "build-essential",
        "ca-certificates",
        "curl",
        "git",
        "gnupg",
        "lsb-release",
        "pkg-config",
        "software-properties-common",
        "wget",
    )
    .run_commands(
        "wget -qO /tmp/llvm.sh https://apt.llvm.org/llvm.sh && bash /tmp/llvm.sh 21 && apt-get install -y libclang-21-dev && rm /tmp/llvm.sh",
        "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.100.0",
        "rustup toolchain install 1.99.1 --profile minimal --component rust-src,rustc-dev,llvm-tools",
    )
    .pip_install(PYDANTIC)
    .add_local_dir(REPO / "xtask", f"{SRC}/xtask", copy=True, ignore=IGNORE)
    .run_commands(
        f"cargo build --release --locked --manifest-path {SRC}/xtask/Cargo.toml --target-dir {LAYOUT.xtask_target}",
        f"mkdir -p {LAYOUT.xtask_bin.parent} && cp {LAYOUT.xtask_target}/release/xtask {LAYOUT.xtask_bin}",
        f"{LAYOUT.xtask_bin} --root {SRC} build install-oxide",
    )
    # the generator is a member of the root workspace, so its manifest and every member come along
    .add_local_file(REPO / "Cargo.toml", f"{SRC}/Cargo.toml", copy=True)
    .add_local_file(REPO / "Cargo.lock", f"{SRC}/Cargo.lock", copy=True)
    .add_local_dir(REPO / "cli", f"{SRC}/cli", copy=True, ignore=IGNORE)
    .add_local_dir(REPO / "remote/client", f"{SRC}/remote/client", copy=True, ignore=IGNORE)
    .add_local_dir(REPO / "gen", f"{SRC}/gen", copy=True, ignore=IGNORE)
    .add_local_dir(REPO / "host", f"{SRC}/host", copy=True, ignore=IGNORE)
    .add_local_dir(REPO / "kernels", f"{SRC}/kernels", copy=True, ignore=IGNORE)
    .add_local_dir(REPO / "model", f"{SRC}/model", copy=True, ignore=IGNORE + ["sweep"])
    .add_local_dir(COMMUNITY_MODULES, f"{SRC}/third_party/CommunityModules/modules", copy=True)
    .add_local_python_source("warpspec_remote", copy=True)
    .run_commands("python -c 'from warpspec_remote import pipeline; pipeline.bake()'")
    # last, so a new revision doesn't rebuild the toolchain layers above
    .env(VERSION_ENV)
)
# the GPU functions run the binary built on Ubuntu 24.04, so they need its glibc; Modal mounts the
# driver and nvidia-smi into GPU containers
run_image = (
    modal.Image.from_registry("nvidia/cuda:12.8.1-base-ubuntu24.04", add_python="3.12")
    .pip_install(PYDANTIC)
    .env(VERSION_ENV)
    .add_local_python_source("warpspec_remote")
)
web_image = (
    modal.Image.debian_slim(python_version="3.12")
    .pip_install(FASTAPI, PYDANTIC)
    .env(VERSION_ENV)
    .add_local_python_source("warpspec_remote")
)
# only the web image has FastAPI; the other containers skip this import
with web_image.imports():
    from warpspec_remote.web import JobFailed, JobNotFound, JobTimedOut, create_app

app = modal.App("warpspec-remote")
cache = modal.Volume.from_name("warpspec-remote-cache", create_if_missing=True)

# untrusted input: no network, no Modal API, no secrets, no Volume, one input per container, and
# plain data in and out
UNTRUSTED = {
    "block_network": True,
    "restrict_modal_access": True,
    "single_use_containers": True,
    "allow_pickle": False,
}


@app.function(
    image=build_image,
    cpu=8,
    memory=16384,
    timeout=int(LIMITS.gen_timeout_s + LIMITS.ptx_timeout_s + LIMITS.host_timeout_s + 60),
    max_containers=8,
    **UNTRUSTED,
)
def build_model(req: dict) -> dict:
    return pipeline.compile_to_wire(pipeline.compile_model(CheckRequest.model_validate(req), LAYOUT, LIMITS))


def _run(binary: bytes, opts: dict) -> dict:
    with tempfile.TemporaryDirectory() as d:
        return pipeline.run_to_wire(pipeline.run_on_gpu(binary, Options.model_validate(opts), pathlib.Path(d), LIMITS))


GPU_TIMEOUT = int(LIMITS.gpu_timeout_s + 60)


@app.function(image=run_image, gpu="L40S", timeout=GPU_TIMEOUT, max_containers=4, **UNTRUSTED)
def run_l40s(binary: bytes, opts: dict) -> dict:
    return _run(binary, opts)


@app.function(image=run_image, gpu="H100", timeout=GPU_TIMEOUT, max_containers=2, **UNTRUSTED)
def run_h100(binary: bytes, opts: dict) -> dict:
    return _run(binary, opts)


RUNNERS = {"l40s": run_l40s, "h100": run_h100}


# allow_pickle=False also turns pickle off for the calls it makes, so it never unpickles what
# build_model or a GPU function returns
@app.function(image=run_image, volumes={CACHE_MOUNT: cache}, timeout=600, max_containers=16, allow_pickle=False)
def check_job(req: dict) -> dict:
    parsed = CheckRequest.model_validate(req)
    store = pipeline.ArtifactCache(pathlib.Path(CACHE_MOUNT), commit=cache.commit, reload=cache.reload)
    resp = pipeline.run_check(
        parsed,
        modal.current_function_call_id() or "unknown",
        store,
        GENERATOR_VERSION,
        compile_fn=lambda r: pipeline.compile_from_wire(build_model.remote(r.model_dump())),
        run_fn=lambda tier, binary, opts: pipeline.run_from_wire(RUNNERS[tier].remote(binary, opts.model_dump())),
    )
    return resp.model_dump()


@app.function(image=run_image, volumes={CACHE_MOUNT: cache}, timeout=600, schedule=modal.Period(days=1))
def prune_cache() -> dict[str, int]:
    store = pipeline.ArtifactCache(pathlib.Path(CACHE_MOUNT), commit=cache.commit, reload=cache.reload)
    return store.prune(CACHE_MAX_BYTES, CACHE_MAX_AGE_S)


class ModalBackend:
    """Jobs are `check_job` function calls; their ids are Modal's function call ids"""

    def submit(self, req: CheckRequest) -> str:
        return check_job.spawn(req.model_dump()).object_id

    def result(self, job_id: str, timeout_s: float) -> CheckResponse | None:
        try:
            call = modal.FunctionCall.from_id(job_id)
            return CheckResponse.model_validate(call.get(timeout=timeout_s))
        # OutputExpiredError and FunctionTimeoutError subclass modal's TimeoutError, so they go first
        except (modal.exception.NotFoundError, modal.exception.OutputExpiredError, modal.exception.InvalidError) as e:
            raise JobNotFound(job_id) from e
        except modal.exception.FunctionTimeoutError as e:
            # how much GPU time the job used is unknown, so the gateway charges its whole reservation
            raise JobTimedOut(job_id) from e
        # check_job raised or its container died; check_job has allow_pickle=False, so its own
        # exceptions arrive as FunctionCallError, a RemoteError
        except (modal.exception.RemoteError, modal.exception.InternalFailure) as e:
            raise JobFailed(job_id) from e
        except (TimeoutError, modal.exception.TimeoutError):
            return None


@app.function(
    image=web_image,
    secrets=[modal.Secret.from_name("warpspec-remote-auth", required_keys=["MODAL_AUTH_TOKEN"])],
    timeout=150,
    max_containers=4,
)
@modal.concurrent(max_inputs=32)
@modal.asgi_app(label="warpspec-remote")
def api():
    return create_app(os.environ["MODAL_AUTH_TOKEN"], ModalBackend(), GENERATOR_VERSION, sync_wait_s=SYNC_WAIT_S)

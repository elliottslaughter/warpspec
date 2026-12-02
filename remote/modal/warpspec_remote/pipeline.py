"""The build and run pipeline behind POST /v1/check, kept free of Modal so it can be tested locally

A check generates Rust from the spec (tla-gpu-gen), builds it to PTX with cuda-oxide
(`xtask build ptx`, from an xtask binary the image builds) and into a host binary (host/, features
gpu and sweep), then runs that binary on a GPU. The image bakes a kernel crate and a host whose only model is `user`, read from a
fixed path (`Layout.model`), so a build only recompiles the two crates that include it. Every
subprocess gets an allow-listed environment, its own process group, resource limits and a wall
clock, and anything it prints is scrubbed of server paths before it reaches the caller"""

from __future__ import annotations

import hashlib
import json
import logging
import os
import re
import resource
import shutil
import signal
import subprocess
import time
import uuid
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Literal

from .protocol import MAX_NOTE_CHARS, MAX_NOTES, CheckRequest, CheckResponse, Options, is_file_name

# the PTX arch: sm_89 PTX loads on an L40S and JITs forward onto an H100 (sm_90)
ARCH = "sm_89"
MODEL_NAME = "user"
DEFAULT_SLOTS = 1 << 27
DEFAULT_INT_BITS = 5
FRONTIER = 1 << 25
CACHE_FORMAT = 2
log = logging.getLogger("warpspec_remote")


@dataclass(frozen=True)
class Limits:
    """Wall clocks and sizes for one check"""

    gen_timeout_s: float = 30
    ptx_timeout_s: float = 90
    host_timeout_s: float = 90
    gpu_timeout_s: float = 60
    # cuda-oxide takes tens of minutes on generated models over about 1 MB, which
    # `cargo xtask verify gpu-build` skips too
    max_model_bytes: int = 1_000_000
    gen_memory_bytes: int = 4 << 30
    gen_file_bytes: int = 32 << 20
    build_file_bytes: int = 2 << 30
    max_output_bytes: int = 256 << 10
    max_error_chars: int = 4000


@dataclass(frozen=True)
class Layout:
    """Where the image keeps the source tree, the toolchains' outputs and the user's files"""

    root: Path = Path("/opt/warpspec")

    @property
    def src(self) -> Path:
        return self.root / "src"

    @property
    def user(self) -> Path:
        return self.root / "user"

    @property
    def spec_dir(self) -> Path:
        return self.user / "spec"

    @property
    def model(self) -> Path:
        return self.user / "model.rs"

    @property
    def models_rs(self) -> Path:
        return self.user / "models.rs"

    @property
    def lib(self) -> Path:
        return self.src / "third_party/CommunityModules/modules"

    @property
    def gen_bin(self) -> Path:
        return self.root / "bin/tla-gpu-gen"

    @property
    def xtask_bin(self) -> Path:
        return self.root / "bin/xtask"

    @property
    def xtask_target(self) -> Path:
        return self.root / "target/xtask"

    @property
    def gen_target(self) -> Path:
        return self.root / "target/gen"

    @property
    def ptx_target(self) -> Path:
        return self.root / "target/ptx"

    @property
    def host_target(self) -> Path:
        return self.root / "target/host"

    @property
    def host_bin(self) -> Path:
        return self.host_target / "release/tla-gpu-host"

    @property
    def built_ptx(self) -> Path:
        return self.src / f"kernels/ptx/tla_gpu.{ARCH}.ptx"

    @property
    def embedded_ptx(self) -> Path:
        # the host include_str!s this name whatever arch the PTX is for
        return self.src / "kernels/ptx/tla_gpu.sm_120.ptx"


# ---- what a build or a run produced, as it crosses Modal function boundaries ----


@dataclass(frozen=True)
class Built:
    """A host binary with the user's model and kernels compiled in, and the generator's notes,
    such as ASSUMEs it could not evaluate or PROPERTY entries --skip-liveness left unchecked"""

    binary: bytes
    compile_ms: int
    notes: tuple[str, ...] = ()


@dataclass(frozen=True)
class Refused:
    """A build that stopped; `cacheable` when the same input always stops the same way"""

    status: Literal["unsupported", "error"]
    error: str
    compile_ms: int
    cacheable: bool


CompileOutcome = Built | Refused


@dataclass(frozen=True)
class RunOutcome:
    """What one GPU run found"""

    status: Literal["ok", "invariant", "deadlock", "error"]
    gpu_ms: int
    gpu_model: str | None
    counts: tuple[int, int, int] | None = None
    invariant_name: str | None = None
    error: str | None = None


# ---- plain data across the Modal function boundary ----
# The build and GPU functions run untrusted code, so their results cross to `check_job` as plain
# dicts (Modal's `allow_pickle=False` sends CBOR) and are parsed back here, never unpickled


def _strs(v: object, field: str) -> tuple[str, ...]:
    if not isinstance(v, list) or not all(isinstance(x, str) for x in v):
        raise ValueError(f"{field} must be a list of strings")
    return tuple(v)


def _int(v: object, field: str) -> int:
    if not isinstance(v, int) or isinstance(v, bool) or v < 0:
        raise ValueError(f"{field} must be a non-negative integer")
    return v


def compile_to_wire(o: CompileOutcome) -> dict:
    if isinstance(o, Built):
        return {"kind": "built", "binary": o.binary, "compile_ms": o.compile_ms, "notes": list(o.notes)}
    return {
        "kind": "refused",
        "status": o.status,
        "error": o.error,
        "compile_ms": o.compile_ms,
        "cacheable": o.cacheable,
    }


def compile_from_wire(d: object) -> CompileOutcome:
    """Parses `build_model`'s result; raises ValueError on anything else"""
    if not isinstance(d, dict):
        d = {}
    if d.get("kind") == "built" and set(d) == {"kind", "binary", "compile_ms", "notes"}:
        if not isinstance(d["binary"], bytes):
            raise ValueError("binary must be bytes")
        return Built(d["binary"], _int(d["compile_ms"], "compile_ms"), _strs(d["notes"], "notes"))
    if d.get("kind") == "refused" and set(d) == {"kind", "status", "error", "compile_ms", "cacheable"}:
        if d["status"] not in ("unsupported", "error") or not isinstance(d["error"], str):
            raise ValueError("a refusal needs a status and an error")
        if not isinstance(d["cacheable"], bool):
            raise ValueError("cacheable must be a bool")
        return Refused(d["status"], d["error"], _int(d["compile_ms"], "compile_ms"), d["cacheable"])
    raise ValueError("not a compile outcome")


def run_to_wire(r: RunOutcome) -> dict:
    return {
        "status": r.status,
        "gpu_ms": r.gpu_ms,
        "gpu_model": r.gpu_model,
        "counts": list(r.counts) if r.counts else None,
        "invariant_name": r.invariant_name,
        "error": r.error,
    }


def run_from_wire(d: object) -> RunOutcome:
    """Parses a GPU function's result; raises ValueError on anything else"""
    keys = {"status", "gpu_ms", "gpu_model", "counts", "invariant_name", "error"}
    if not isinstance(d, dict) or set(d) != keys:
        raise ValueError("not a run outcome")
    if d["status"] not in ("ok", "invariant", "deadlock", "error"):
        raise ValueError("unknown run status")
    for k in ("gpu_model", "invariant_name", "error"):
        if d[k] is not None and not isinstance(d[k], str):
            raise ValueError(f"{k} must be a string or None")
    counts = d["counts"]
    if counts is not None:
        if not isinstance(counts, list) or len(counts) != 3:
            raise ValueError("counts must be three integers")
        counts = tuple(_int(c, "counts") for c in counts)
    return RunOutcome(d["status"], _int(d["gpu_ms"], "gpu_ms"), d["gpu_model"], counts, d["invariant_name"], d["error"])


# ---- cache keys ----


def effective_int_bits(opts: Options) -> int:
    return opts.int_bits if opts.int_bits is not None else DEFAULT_INT_BITS


def compile_key(req: CheckRequest, generator_version: str, arch: str = ARCH) -> str:
    """SHA-256 of everything that decides the compiled binary: the files, the generator options,
    the generator's version and the PTX arch. Search options (slots, compact_buckets, gpu_tier)
    don't change the binary, so checks that differ only in them share a build"""
    canon = {
        "format": CACHE_FORMAT,
        "generator_version": generator_version,
        "arch": arch,
        "root_module": req.root_module,
        "cfg_name": req.cfg_name,
        "files": sorted(req.files.items()),
        "skip_liveness": req.options.skip_liveness,
        "int_bits": effective_int_bits(req.options),
    }
    blob = json.dumps(canon, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()
    return hashlib.sha256(blob).hexdigest()


# ---- commands ----


def gen_command(layout: Layout, req: CheckRequest) -> list[str]:
    """tla-gpu-gen, run in `layout.spec_dir`"""
    cmd = [str(layout.gen_bin), f"{req.root_module}.tla", req.cfg_name, str(layout.model), "--lib", str(layout.lib)]
    if req.options.skip_liveness:
        cmd.append("--skip-liveness")
    return cmd + ["--int-bits", str(effective_int_bits(req.options))]


def ptx_command(layout: Layout, arch: str = ARCH) -> list[str]:
    """`cargo xtask build ptx`, the same build the repository's own GPU runs use, from the
    prebuilt xtask binary so a check compiles nothing but the kernels"""
    return [str(layout.xtask_bin), "--root", str(layout.src), "build", "ptx", arch]


def host_command() -> list[str]:
    """The host build, run in `layout.src / "host"`; the image fetched every crate already"""
    return ["cargo", "build", "--release", "--offline", "--features", "gpu,sweep"]


def gpu_command(binary: Path, opts: Options) -> list[str]:
    """One GPU search of the `user` model. Protocol version 1 sends no counterexample, so the
    host skips its trace search, which would add an unbounded CPU pass to billed GPU time"""
    slots = opts.slots if opts.slots is not None else DEFAULT_SLOTS
    cmd = [str(binary), "gen-gpu-bfs", "--model", MODEL_NAME, "--slots", str(slots), "--frontier", str(FRONTIER)]
    if opts.compact_buckets is not None:
        cmd += ["--compact", str(opts.compact_buckets)]
    if opts.skip_liveness:
        cmd.append("--skip-liveness")
    return cmd + ["--no-trace"]


# the only variables a subprocess inherits; secrets such as the Modal auth token never pass
ENV_ALLOW = (
    "PATH",
    "HOME",
    "LANG",
    "LC_ALL",
    "TERM",
    "RUSTUP_HOME",
    "CUDA_HOME",
    "LD_LIBRARY_PATH",
    "NVIDIA_VISIBLE_DEVICES",
    "NVIDIA_DRIVER_CAPABILITIES",
    "CUDA_VISIBLE_DEVICES",
    "LIBCLANG_PATH",
)


def sanitized_env(base: Mapping[str, str], extra: Mapping[str, str] | None = None) -> dict[str, str]:
    env = {k: base[k] for k in ENV_ALLOW if k in base}
    env.update(extra or {})
    return env


def build_env(layout: Layout, base: Mapping[str, str]) -> dict[str, str]:
    """The environment of the PTX and host builds"""
    return sanitized_env(
        base,
        {
            "TLAGPU_TARGET": str(layout.ptx_target),
            "CARGO_TARGET_DIR": str(layout.host_target),
            "CARGO_NET_OFFLINE": "true",
            "CARGO_PROFILE_RELEASE_DEBUG": "0",
            "CARGO_TERM_COLOR": "never",
            # rustc recurses deeply on large generated files
            "RUST_MIN_STACK": str(256 << 20),
            "TLA_SWEEP_MODELS": str(layout.models_rs),
        },
    )


# ---- running a subprocess within bounds ----


@dataclass(frozen=True)
class Rlimits:
    """Resource limits applied in the child before it execs"""

    address_space: int | None = None
    file_size: int | None = None

    def apply(self) -> None:
        resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
        if self.address_space is not None:
            resource.setrlimit(resource.RLIMIT_AS, (self.address_space, self.address_space))
        if self.file_size is not None:
            resource.setrlimit(resource.RLIMIT_FSIZE, (self.file_size, self.file_size))


@dataclass(frozen=True)
class Completed:
    returncode: int
    stdout: str
    stderr: str
    timed_out: bool
    elapsed_ms: int
    # stderr is only its last `max_output` bytes
    stderr_cut: bool = False

    @property
    def text(self) -> str:
        return self.stdout + self.stderr


def run_bounded(
    cmd: Sequence[str], *, cwd: Path, env: Mapping[str, str], timeout_s: float, limits: Rlimits, max_output: int
) -> Completed:
    """Runs `cmd` in its own process group with `limits`, killing the whole group after `timeout_s`"""
    start = time.monotonic()
    p = subprocess.Popen(
        list(cmd),
        cwd=cwd,
        env=dict(env),
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        start_new_session=True,
        preexec_fn=limits.apply,  # noqa: PLW1509 - the build and GPU functions run one subprocess at a time on one thread
    )
    timed_out = False
    try:
        out, err = p.communicate(timeout=timeout_s)
    except subprocess.TimeoutExpired:
        timed_out = True
        # the group, so cargo's rustc children die with it
        os.killpg(p.pid, signal.SIGKILL)
        out, err = p.communicate()

    def cut(b: bytes) -> str:
        return b[-max_output:].decode(errors="replace")

    elapsed_ms = int((time.monotonic() - start) * 1000)
    return Completed(p.returncode, cut(out), cut(err), timed_out, elapsed_ms, len(err) > max_output)


# ---- what callers see of a subprocess's output ----

_ANSI = re.compile(r"\x1b\[[0-9;]*[A-Za-z]")
_ABS_PATH = re.compile(r"(?<![\w.~-])/(?:[\w.+-]+/)+([\w.+-]*)")


def scrub(text: str, max_chars: int) -> str:
    """`text` without ANSI codes, with every absolute path cut to its last component, and at most
    the last `max_chars` characters of it"""
    text = _ANSI.sub("", text)
    text = _ABS_PATH.sub(lambda m: m.group(1) or "/", text)
    text = text.strip()
    return text if len(text) <= max_chars else "..." + text[-max_chars:]


def _signal_name(code: int) -> str:
    try:
        return signal.Signals(-code).name
    except ValueError:
        return f"signal {-code}"


# ---- what a generated model may contain ----

# gen/src/emit.rs writes user text into comments unescaped (remote/SECURITY.md, finding 1), so a
# spec can put lines of its own into the generated Rust. Until that is fixed, refuse any model
# that names something able to read files or the environment at compile time, or reach the OS at
# run time. Injected text has to start a line of its own to leave a comment, and a line that
# starts with `//` is never code (it is a comment, doc text, or data inside a string or block
# comment), so those lines are skipped: generated layout tables name spec variables such as
# `alloc`. Lines end only at `\n` in Rust, and only spaces and tabs count as indentation here, so
# any disagreement with rustc about where a line starts means more scanning, not less.
# Generated models open inline `trace` and `live` modules that name their parent's items through
# `super::` and format with `core::fmt`, so those exact forms pass: an inline module loads no
# file, a single `super::` reaches only the model or the host module that includes it, and
# `core::fmt` has no OS access. Climbing further (`super::super`) or loading a module from a
# file (`mod x;`) is still refused
_FORBIDDEN = re.compile(
    r"\b(?:include|include_str|include_bytes|env|option_env|asm|global_asm|naked_asm|concat_idents)\s*!"
    r"|\b(?:std|core|alloc|crate|extern|mod|macro_rules|proc_macro)\b"
    r"|\bsuper\s*::\s*super\b"
    r"|#\s*!?\s*\[\s*(?:path|link|link_name|link_section|export_name|no_mangle|used|naked|unsafe)\b"
)
_INNER_ATTR = re.compile(r"#\s*!\s*\[(?!allow\()")
# whole lines the generator emits that would otherwise match `_FORBIDDEN`: the inline modules'
# headers, and the tables of variable, action and invariant names, which may be words such as
# `alloc`. The generator writes those names with `{:?}`, so each is one plain string literal
# with its quotes and backslashes escaped, and a line that is nothing but such literals in the
# table's own syntax holds no code
_STR = r'"(?:[^"\\\n]|\\.)*"'
_EMITTED = re.compile(
    r"[ \t]*(?:pub mod (?:trace|live) \{|use core::fmt::\{self, Write\};"
    rf"|pub const (?:VAR|SLOT|INVARIANT)_NAMES: &\[&str\] = &\[(?:{_STR}(?:, {_STR})*)?\];)[ \t]*"
)


# the generator writes `pub const ON: bool = true;` in the model's `live` module when the cfg has
# PROPERTY entries it checks; the GPU driver checks safety only and refuses such a model
_LIVE_ON = re.compile(r"^[ \t]*pub const ON: bool = true;", re.MULTILINE)


_NOTE = re.compile(r"^note: (.+)$", re.MULTILINE)


def _unchecked_assume(note: str) -> bool:
    # the test the CLI sorts notes into `unchecked_assumptions` with (cli/src/generator.rs)
    return note.startswith("ASSUME ") and " not checked" in note


def _fit_note(note: str) -> str:
    """`note` within MAX_NOTE_CHARS, keeping its start and end, which say what it is about and
    whether it was checked"""
    if len(note) <= MAX_NOTE_CHARS:
        return note
    half = (MAX_NOTE_CHARS - 3) // 2
    return note[:half] + "..." + note[-(MAX_NOTE_CHARS - 3 - half) :]


# what stands in for notes lost when the generator's stderr was cut, read as an unchecked ASSUME so
# a pass still warns that the result may rest on one
NOTES_CUT = "ASSUME entries: some may be not checked; the generator's notes were too long to read in full"


def generator_notes(stderr: str, cut: bool = False) -> tuple[str, ...]:
    """The generator's `note:` lines, scrubbed of server paths and within a response's bounds.
    What a report must not lose comes first: the PROPERTY entries left unchecked, then the ASSUMEs
    the generator could not evaluate. When there are more notes than a response carries, the last
    one counts what was left out, and is itself an unchecked ASSUME when an ASSUME was among them"""
    found = [_fit_note(n) for n in (scrub(n, 1 << 20) for n in _NOTE.findall(_ANSI.sub("", stderr))) if n]
    if cut:
        found.append(NOTES_CUT)
    notes = sorted(found, key=lambda n: 0 if n.startswith("SAFETY ONLY") else 1 if _unchecked_assume(n) else 2)
    if len(notes) <= MAX_NOTES:
        return tuple(notes)
    kept, dropped = notes[: MAX_NOTES - 1], notes[MAX_NOTES - 1 :]
    assumes = sum(map(_unchecked_assume, dropped))
    cap = f"a response carries at most {MAX_NOTES} notes"
    last = (
        f"ASSUME entries: {assumes} more not checked, and {len(dropped) - assumes} other notes, not listed ({cap})"
        if assumes
        else f"{len(dropped)} more notes not listed ({cap})"
    )
    return (*kept, last)


def checks_properties(src: str) -> bool:
    """Whether a generated model carries PROPERTY checks, which only the CPU driver runs"""
    return _LIVE_ON.search(src) is not None


def forbidden_constructs(src: str) -> list[str]:
    """The constructs in a generated model that the remote service refuses to compile, deduplicated"""
    code = "\n".join(
        line for line in src.split("\n") if not line.lstrip(" \t").startswith("//") and not _EMITTED.fullmatch(line)
    )
    hits = [m.group(0) for m in _FORBIDDEN.finditer(code)] + [m.group(0) for m in _INNER_ATTR.finditer(code)]
    return list(dict.fromkeys(re.sub(r"\s+", "", h) for h in hits))


# ---- the build ----


def write_spec(layout: Layout, req: CheckRequest) -> None:
    """Writes the request's files into an emptied `layout.spec_dir`"""
    if layout.spec_dir.exists():
        shutil.rmtree(layout.spec_dir)
    layout.spec_dir.mkdir(parents=True)
    for name, text in req.files.items():
        # the protocol already holds names to [A-Za-z0-9_]+.(tla|cfg); this is the last line
        if not is_file_name(name):
            raise ValueError(f"refusing file name {name!r}")
        # O_EXCL in a directory just made, so no planted symlink is followed
        fd = os.open(layout.spec_dir / name, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            f.write(text)


def compile_model(
    req: CheckRequest,
    layout: Layout = Layout(),
    limits: Limits = Limits(),
    base_env: Mapping[str, str] | None = None,
    run: Callable[..., Completed] = run_bounded,
) -> CompileOutcome:
    """Generates, builds the PTX and builds the host for `req`; never raises on bad input"""
    start = time.monotonic()
    base_env = os.environ if base_env is None else base_env

    def ms() -> int:
        return int((time.monotonic() - start) * 1000)

    def refuse(status: Literal["unsupported", "error"], msg: str, cacheable: bool = False) -> Refused:
        return Refused(status, msg, ms(), cacheable)

    write_spec(layout, req)
    layout.model.unlink(missing_ok=True)
    g = run(
        gen_command(layout, req),
        cwd=layout.spec_dir,
        env=sanitized_env(base_env, {"RUST_BACKTRACE": "0"}),
        timeout_s=limits.gen_timeout_s,
        limits=Rlimits(limits.gen_memory_bytes, limits.gen_file_bytes),
        max_output=limits.max_output_bytes,
    )
    if g.timed_out:
        return refuse("unsupported", f"the generator ran past {limits.gen_timeout_s:.0f} s")
    if g.returncode < 0:
        # a stack overflow or the memory limit ends the generator with a signal
        return refuse(
            "unsupported",
            f"the generator stopped with {_signal_name(g.returncode)}, usually from "
            "nesting too deep or a set too large to fold",
            cacheable=True,
        )
    if g.returncode != 0 or not layout.model.is_file():
        return refuse("unsupported", scrub(g.text, limits.max_error_chars) or "the generator failed", cacheable=True)
    size = layout.model.stat().st_size
    if size > limits.max_model_bytes:
        return refuse(
            "unsupported",
            f"the generated model is {size} bytes; the remote service builds at most {limits.max_model_bytes}",
            cacheable=True,
        )
    src = layout.model.read_text(errors="replace")
    if checks_properties(src):
        return refuse(
            "unsupported",
            "the config lists PROPERTY entries, which the remote GPU does not check; "
            "rerun with --skip-liveness to check safety only, or check locally with --cpu",
            cacheable=True,
        )
    bad = forbidden_constructs(src)
    if bad:
        return refuse(
            "unsupported",
            f"the generated model contains {', '.join(bad[:5])}, which the remote service refuses to compile",
            cacheable=True,
        )

    benv = build_env(layout, base_env)
    blim = Rlimits(file_size=limits.build_file_bytes)
    p = run(
        ptx_command(layout),
        cwd=layout.src,
        env=benv,
        timeout_s=limits.ptx_timeout_s,
        limits=blim,
        max_output=limits.max_output_bytes,
    )
    if p.timed_out:
        return refuse("unsupported", f"the PTX build ran past {limits.ptx_timeout_s:.0f} s")
    if p.returncode != 0:
        return refuse("error", "the PTX build failed: " + scrub(p.text, limits.max_error_chars))
    shutil.copyfile(layout.built_ptx, layout.embedded_ptx)

    h = run(
        host_command(),
        cwd=layout.src / "host",
        env=benv,
        timeout_s=limits.host_timeout_s,
        limits=blim,
        max_output=limits.max_output_bytes,
    )
    if h.timed_out:
        return refuse("unsupported", f"the host build ran past {limits.host_timeout_s:.0f} s")
    if h.returncode != 0:
        return refuse("error", "the host build failed: " + scrub(h.text, limits.max_error_chars))
    return Built(layout.host_bin.read_bytes(), ms(), generator_notes(g.stderr, g.stderr_cut))


# ---- the GPU run ----

_CHECKER_ERROR = re.compile(r"checker error: (.+)")


def parse_run(c: Completed, gpu_ms: int, gpu_model: str | None, limits: Limits = Limits()) -> RunOutcome:
    """The outcome of one `gen-gpu-bfs` run from its exit status and output"""
    if c.timed_out:
        return RunOutcome("error", gpu_ms, gpu_model, error=f"the GPU search ran past {limits.gpu_timeout_s:.0f} s")
    if c.returncode == 0:
        try:
            r = json.loads(c.stdout.strip().splitlines()[-1])
            counts = (int(r["distinct"]), int(r["generated_all"]), int(r["depth"]))
        except (IndexError, ValueError, KeyError, TypeError):
            return RunOutcome("error", gpu_ms, gpu_model, error="the GPU run printed no result")
        device = r.get("extra", {}).get("device")
        return RunOutcome("ok", gpu_ms, device if isinstance(device, str) else gpu_model, counts=counts)
    text = _ANSI.sub("", c.text)
    m = _CHECKER_ERROR.search(text)
    if m:
        msg = m.group(1).strip()
        if msg == "deadlock":
            return RunOutcome("deadlock", gpu_ms, gpu_model)
        # one failure only: "invariant violated: X, table full" is an error, not a verdict
        if msg.startswith("invariant violated: ") and ", " not in msg:
            return RunOutcome("invariant", gpu_ms, gpu_model, invariant_name=msg.removeprefix("invariant violated: "))
        return RunOutcome("error", gpu_ms, gpu_model, error=scrub(msg, limits.max_error_chars))
    if c.returncode < 0:
        return RunOutcome("error", gpu_ms, gpu_model, error=f"the GPU run stopped with {_signal_name(c.returncode)}")
    return RunOutcome("error", gpu_ms, gpu_model, error="the GPU run failed: " + scrub(text, limits.max_error_chars))


def gpu_name(base_env: Mapping[str, str]) -> str | None:
    try:
        p = subprocess.run(
            ["nvidia-smi", "--query-gpu=name", "--format=csv,noheader"],
            check=False,
            capture_output=True,
            text=True,
            timeout=10,
            env=sanitized_env(base_env),
        )
        return p.stdout.strip().splitlines()[0] if p.returncode == 0 and p.stdout.strip() else None
    except (OSError, subprocess.TimeoutExpired):
        return None


def run_on_gpu(
    binary: bytes,
    opts: Options,
    workdir: Path,
    limits: Limits = Limits(),
    base_env: Mapping[str, str] | None = None,
    run: Callable[..., Completed] = run_bounded,
    name: Callable[[Mapping[str, str]], str | None] = gpu_name,
) -> RunOutcome:
    """Writes `binary` to `workdir` and runs one search with it"""
    start = time.monotonic()
    base_env = os.environ if base_env is None else base_env
    workdir.mkdir(parents=True, exist_ok=True)
    exe = workdir / "tla-gpu-host"
    exe.write_bytes(binary)
    exe.chmod(0o700)
    model = name(base_env)
    # the PTX JIT cache, so a reused container skips the JIT
    env = sanitized_env(
        base_env,
        {"CUDA_CACHE_PATH": str(workdir / "nv-cache"), "CUDA_CACHE_MAXSIZE": str(1 << 30), "RUST_BACKTRACE": "0"},
    )
    c = run(
        gpu_command(exe, opts),
        cwd=workdir,
        env=env,
        timeout_s=limits.gpu_timeout_s,
        limits=Rlimits(file_size=64 << 20),
        max_output=limits.max_output_bytes,
    )
    return parse_run(c, int((time.monotonic() - start) * 1000), model, limits)


# ---- the content-addressed cache ----


class ArtifactCache:
    """Compiled binaries and deterministic refusals under `root/v1/<key[:2]>/<key>/`, written to a
    temporary directory and renamed into place, with each binary's SHA-256 checked on load"""

    def __init__(
        self, root: Path, commit: Callable[[], None] = lambda: None, reload: Callable[[], None] = lambda: None
    ):
        self.root = root
        self._commit = commit
        self._reload = reload

    def _dir(self, key: str) -> Path:
        if not re.fullmatch(r"[0-9a-f]{64}", key):
            raise ValueError("cache keys are SHA-256 hex digests")
        return self.root / f"v{CACHE_FORMAT}" / key[:2] / key

    def load(self, key: str) -> CompileOutcome | None:
        d = self._dir(key)
        try:
            self._reload()
        except Exception:  # a failed reload only means a staler view
            log.warning("cache volume reload failed", exc_info=True)
        try:
            meta = json.loads((d / "meta.json").read_text())
            if meta["kind"] == "built":
                blob = (d / "host").read_bytes()
                if hashlib.sha256(blob).hexdigest() != meta["sha256"]:
                    return None
                return Built(blob, int(meta["compile_ms"]), _strs(meta["notes"], "notes"))
            if meta["kind"] == "refused":
                return Refused(meta["status"], meta["error"], int(meta["compile_ms"]), True)
        except (OSError, ValueError, KeyError, TypeError):
            return None
        return None

    def store(self, key: str, outcome: CompileOutcome) -> bool:
        """Saves `outcome` unless it is a refusal that may not repeat; returns whether it saved. A
        failed write is only a missed save, so the check that built `outcome` still runs"""
        if isinstance(outcome, Refused) and not outcome.cacheable:
            return False
        final = self._dir(key)
        tmp = self.root / "tmp" / uuid.uuid4().hex
        try:
            return self._store(final, tmp, outcome)
        except Exception:  # a full or failing Volume must not fail a check whose build succeeded
            log.warning("cache store failed", exc_info=True)
            shutil.rmtree(tmp, ignore_errors=True)
            return False

    def _store(self, final: Path, tmp: Path, outcome: CompileOutcome) -> bool:
        if final.exists():
            return False
        tmp.mkdir(parents=True)
        if isinstance(outcome, Built):
            (tmp / "host").write_bytes(outcome.binary)
            meta = {
                "kind": "built",
                "sha256": hashlib.sha256(outcome.binary).hexdigest(),
                "compile_ms": outcome.compile_ms,
                "notes": list(outcome.notes),
            }
        else:
            meta = {
                "kind": "refused",
                "status": outcome.status,
                "error": outcome.error,
                "compile_ms": outcome.compile_ms,
            }
        (tmp / "meta.json").write_text(json.dumps(meta))
        final.parent.mkdir(parents=True, exist_ok=True)
        try:
            os.rename(tmp, final)
        except OSError:
            # another container stored the same key first
            shutil.rmtree(tmp, ignore_errors=True)
            return False
        self._commit()
        return True

    def prune(self, max_bytes: int, max_age_s: float, now: float | None = None) -> dict[str, int]:
        """Deletes entries built more than `max_age_s` ago, then the oldest until the rest fit in
        `max_bytes`, along with abandoned temporary directories and other cache formats"""
        now = time.time() if now is None else now
        self._reload()
        current = self.root / f"v{CACHE_FORMAT}"
        for d in self.root.iterdir() if self.root.exists() else []:
            if d.name == "tmp":
                # a store takes seconds, so an hour-old temporary directory was abandoned
                for t in d.iterdir():
                    if now - t.stat().st_mtime > 3600:
                        shutil.rmtree(t, ignore_errors=True)
            elif d != current and d.is_dir():
                shutil.rmtree(d, ignore_errors=True)
        removed = 0
        entries: list[tuple[float, int, Path]] = []
        for d in current.glob("*/*") if current.exists() else []:
            try:
                built = (d / "meta.json").stat().st_mtime
                size = sum(f.stat().st_size for f in d.iterdir())
            except OSError:
                built, size = 0.0, 0
            entries.append((built, size, d))
        entries.sort()
        total = sum(size for _, size, _ in entries)
        for built, size, d in entries:
            if now - built <= max_age_s and total <= max_bytes:
                continue
            shutil.rmtree(d, ignore_errors=True)
            total -= size
            removed += 1
        self._commit()
        return {"removed": removed, "kept": len(entries) - removed, "bytes": total}


# ---- one whole check ----


def run_check(
    req: CheckRequest,
    job_id: str,
    cache: ArtifactCache,
    generator_version: str,
    compile_fn: Callable[[CheckRequest], CompileOutcome],
    run_fn: Callable[[Literal["l40s", "h100"], bytes, Options], RunOutcome],
) -> CheckResponse:
    """Builds (or loads) the model for `req` and runs it on the requested GPU"""
    start = time.monotonic()
    key = compile_key(req, generator_version)
    outcome = cache.load(key)
    cached = outcome is not None
    if outcome is None:
        outcome = compile_fn(req)
        cache.store(key, outcome)
    compile_ms = 0 if cached else outcome.compile_ms

    def elapsed() -> int:
        return int((time.monotonic() - start) * 1000)

    if isinstance(outcome, Refused):
        return CheckResponse(
            status=outcome.status,
            job_id=job_id,
            elapsed_ms=elapsed(),
            compile_ms=compile_ms,
            gpu_ms=0,
            cached=cached,
            error=outcome.error,
        )
    r = run_fn(req.options.gpu_tier, outcome.binary, req.options)
    counts = dict(zip(("distinct", "generated", "depth"), r.counts)) if r.counts else {}
    return CheckResponse(
        status=r.status,
        job_id=job_id,
        elapsed_ms=elapsed(),
        compile_ms=compile_ms,
        gpu_ms=r.gpu_ms,
        cached=cached,
        gpu_model=r.gpu_model,
        invariant_name=r.invariant_name,
        error=r.error,
        notes=list(outcome.notes),
        **counts,
    )


# ---- image baking ----

_GEN_KERNELS_CALL = re.compile(r"^gen_kernels! \{\n.*?^\}\n", re.MULTILINE | re.DOTALL)


def user_kernels_lib(lib_rs: str, model: Path) -> str:
    """kernels/src/lib.rs with its one `gen_kernels!` call replaced by the `user` model at `model`"""
    calls = _GEN_KERNELS_CALL.findall(lib_rs)
    if len(calls) != 1:
        raise ValueError(f"expected one gen_kernels! call in kernels/src/lib.rs, found {len(calls)}")
    n = MODEL_NAME
    entry = f'gen_kernels! {{\n    {n} => "{model}": {n}_seed, {n}_expand, {n}_expand_inline, {n}_filter, {n}_vinsert;\n}}\n'
    return _GEN_KERNELS_CALL.sub(lambda _: entry, lib_rs)


def user_models_rs(model: Path) -> str:
    """The TLA_SWEEP_MODELS file naming only the `user` model"""
    return f'// written by remote/modal/warpspec_remote/pipeline.py\nmodels! {{\n    {MODEL_NAME} => "{model}",\n}}\n'


def bake(layout: Layout = Layout(), seed_model: str = "ewd998_n3", base_env: Mapping[str, str] | None = None) -> None:
    """Image-time setup: builds the generator, points the kernel crate and the host at
    `layout.model`, and builds both once with a seed model so a check rebuilds only those two crates"""
    base_env = dict(os.environ if base_env is None else base_env)
    if not str(layout.model).isascii() or '"' in str(layout.model):
        raise ValueError("the model path goes into Rust string literals")
    layout.user.mkdir(parents=True, exist_ok=True)
    (layout.root / "bin").mkdir(parents=True, exist_ok=True)
    lib = layout.src / "kernels/src/lib.rs"
    lib.write_text(user_kernels_lib(lib.read_text(), layout.model))
    layout.models_rs.write_text(user_models_rs(layout.model))

    def must(cmd: Sequence[str], cwd: Path, env: Mapping[str, str]) -> None:
        print("+", " ".join(cmd), flush=True)
        subprocess.run(list(cmd), cwd=cwd, env=dict(env), check=True)

    must(
        ["cargo", "build", "--release", "--locked", "-p", "tla-gpu-gen"],
        layout.src,
        {**base_env, "CARGO_TARGET_DIR": str(layout.gen_target)},
    )
    shutil.copy2(layout.gen_target / "release/tla-gpu-gen", layout.gen_bin)
    shutil.copyfile(layout.src / f"model/gen/{seed_model}.rs", layout.model)
    # the same environment as a check, but online, so cargo fetches what the builds need
    env = {**base_env, **build_env(layout, base_env)}
    env.pop("CARGO_NET_OFFLINE")
    must(ptx_command(layout), layout.src, env)
    shutil.copyfile(layout.built_ptx, layout.embedded_ptx)
    must([c for c in host_command() if c != "--offline"], layout.src / "host", env)
    layout.model.unlink()
    layout.host_bin.unlink()

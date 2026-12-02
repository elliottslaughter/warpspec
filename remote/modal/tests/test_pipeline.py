"""The pipeline without Modal or a GPU: request parsing, cache keys, command assembly, bounded
subprocesses, output parsing, the build sequence with a faked toolchain, and the cache"""

from __future__ import annotations

import json
import os
import pathlib
import sys
import time

import pytest
from pydantic import ValidationError

from warpspec_remote import pipeline
from warpspec_remote.pipeline import (
    ArtifactCache,
    Built,
    Completed,
    Layout,
    Limits,
    Refused,
    Rlimits,
    RunOutcome,
    compile_key,
    compile_model,
    gpu_command,
    parse_run,
    run_bounded,
    run_check,
    scrub,
)
from warpspec_remote.protocol import CheckRequest, CheckResponse, Options

REPO = pathlib.Path(__file__).resolve().parents[3]
SPEC = "---- MODULE Spec ----\nVARIABLE x\nInit == x = 0\nNext == x' = 1 - x\n====\n"
CFG = "INIT Init\nNEXT Next\n"


def req(**over) -> CheckRequest:
    body = {"root_module": "Spec", "cfg_name": "Spec.cfg", "files": {"Spec.tla": SPEC, "Spec.cfg": CFG}}
    body.update(over)
    return CheckRequest.model_validate(body)


# ---- the protocol ----


@pytest.mark.parametrize(
    "over",
    [
        {"files": {"../Spec.tla": SPEC, "Spec.cfg": CFG}},
        {"files": {"a/Spec.tla": SPEC, "Spec.cfg": CFG}},
        {"files": {".Spec.tla": SPEC, "Spec.cfg": CFG}},
        {"files": {"Spec.tla": SPEC, "Spec.cfg": CFG, "Spec.rs": ""}},
        {"files": {"Spec.cfg": CFG}},
        {"files": {f"M{i}.tla": "" for i in range(65)} | {"Spec.tla": SPEC, "Spec.cfg": CFG}},
        {"root_module": "123"},
        {"root_module": "Spec;rm"},
        {"cfg_name": "Spec.tla"},
        {"cfg_name": "Other.cfg"},
        {"extra": 1},
        {"options": {"skip_liveness": "true"}},
        {"options": {"slots": 100}},
        {"options": {"slots": 1 << 32}},
        {"options": {"int_bits": 17}},
        {"options": {"int_bits": 8.0}},
        {"options": {"compact_buckets": 1 << 29}},
        {"options": {"gpu_tier": "a100"}},
        {"options": {"frontier": 4}},
    ],
)
def test_requests_outside_the_protocol_are_refused(over):
    with pytest.raises(ValidationError):
        req(**over)


def test_a_valid_request_takes_defaults():
    r = req(options={"int_bits": 8})
    assert r.options == Options(int_bits=8)
    assert r.options.gpu_tier == "l40s" and r.options.slots is None


def test_responses_are_consistent_by_construction():
    base = {"job_id": "fc-1", "elapsed_ms": 1, "compile_ms": 0, "gpu_ms": 0, "cached": False}
    ok = CheckResponse(status="ok", distinct=3, generated=4, depth=2, **base)
    assert ok.wire() == {**base, "status": "ok", "distinct": 3, "generated": 4, "depth": 2, "gpu_model": None}
    for bad in [
        {"status": "ok"},
        {"status": "invariant"},
        {"status": "error"},
        {"status": "deadlock", "error": "x"},
        {"status": "invariant", "invariant_name": "I", "distinct": 1},
    ]:
        with pytest.raises(ValidationError):
            CheckResponse(**bad, **base)


# ---- cache keys ----


def test_compile_key_covers_exactly_what_changes_the_binary():
    k = compile_key(req(), "rev1")
    assert len(k) == 64 and k == compile_key(req(), "rev1")
    # file order and search options don't matter
    swapped = req(files={"Spec.cfg": CFG, "Spec.tla": SPEC})
    assert compile_key(swapped, "rev1") == k
    assert compile_key(req(options={"slots": 1 << 20, "gpu_tier": "h100", "compact_buckets": 1 << 20}), "rev1") == k
    # the default int_bits and an explicit 5 build the same model
    assert compile_key(req(options={"int_bits": 5}), "rev1") == k
    different = [
        compile_key(req(), "rev2"),
        compile_key(req(), "rev1", arch="sm_90"),
        compile_key(req(files={"Spec.tla": SPEC + " ", "Spec.cfg": CFG}), "rev1"),
        compile_key(req(options={"int_bits": 8}), "rev1"),
        compile_key(req(options={"skip_liveness": True}), "rev1"),
        compile_key(req(files={"Spec.tla": SPEC, "Spec.cfg": CFG, "Other.cfg": CFG}, cfg_name="Other.cfg"), "rev1"),
    ]
    assert len({k, *different}) == len(different) + 1


# ---- commands ----


def test_commands_are_assembled_from_parsed_options():
    lay = Layout(pathlib.Path("/w"))
    assert pipeline.gen_command(lay, req(options={"skip_liveness": True, "int_bits": 8})) == [
        "/w/bin/tla-gpu-gen",
        "Spec.tla",
        "Spec.cfg",
        "/w/user/model.rs",
        "--lib",
        "/w/src/third_party/CommunityModules/modules",
        "--skip-liveness",
        "--int-bits",
        "8",
    ]
    assert pipeline.gen_command(lay, req())[-2:] == ["--int-bits", "5"]
    assert pipeline.ptx_command(lay) == ["/w/bin/xtask", "--root", "/w/src", "build", "ptx", "sm_89"]
    assert pipeline.host_command() == ["cargo", "build", "--release", "--offline", "--features", "gpu,sweep"]
    exe = pathlib.Path("/t/host")
    assert gpu_command(exe, Options()) == [
        "/t/host",
        "gen-gpu-bfs",
        "--model",
        "user",
        "--slots",
        str(1 << 27),
        "--frontier",
        str(1 << 25),
        "--no-trace",
    ]
    assert gpu_command(exe, Options(slots=1 << 20, compact_buckets=1 << 12, skip_liveness=True))[-6:] == [
        "--frontier",
        str(1 << 25),
        "--compact",
        "4096",
        "--skip-liveness",
        "--no-trace",
    ]


def test_subprocess_env_is_an_allow_list():
    base = {
        "PATH": "/bin",
        "HOME": "/root",
        "MODAL_AUTH_TOKEN": "s3cret",
        "AWS_SECRET_ACCESS_KEY": "x",
        "MODAL_TOKEN_ID": "y",
        "LD_PRELOAD": "/evil.so",
    }
    env = pipeline.build_env(Layout(pathlib.Path("/w")), base)
    assert "MODAL_AUTH_TOKEN" not in env and "AWS_SECRET_ACCESS_KEY" not in env and "MODAL_TOKEN_ID" not in env
    assert "LD_PRELOAD" not in env
    assert (
        env["PATH"] == "/bin" and env["CARGO_NET_OFFLINE"] == "true" and env["TLA_SWEEP_MODELS"] == "/w/user/models.rs"
    )


# ---- bounded subprocesses ----


def test_run_bounded_kills_the_whole_group_on_timeout(tmp_path):
    marker = tmp_path / "late"
    script = f"(sleep 2; touch {marker}) & sleep 30"
    start = time.monotonic()
    c = run_bounded(
        ["sh", "-c", script],
        cwd=tmp_path,
        env={"PATH": os.environ["PATH"]},
        timeout_s=0.5,
        limits=Rlimits(),
        max_output=1024,
    )
    assert c.timed_out and time.monotonic() - start < 5
    time.sleep(2.5)
    # the background child died with its group, so it never touched the marker
    assert not marker.exists()


def test_run_bounded_passes_only_the_given_env_and_limits(tmp_path):
    os.environ["WARPSPEC_TEST_SECRET"] = "leak"
    try:
        c = run_bounded(
            [
                sys.executable,
                "-c",
                (
                    "import os, resource; print(sorted(os.environ)); "
                    "print(resource.getrlimit(resource.RLIMIT_AS)[0], resource.getrlimit(resource.RLIMIT_CORE)[0])"
                ),
            ],
            cwd=tmp_path,
            env={"PATH": os.environ["PATH"]},
            timeout_s=20,
            limits=Rlimits(address_space=2 << 30),
            max_output=4096,
        )
    finally:
        del os.environ["WARPSPEC_TEST_SECRET"]
    assert c.returncode == 0, c.stderr
    assert "WARPSPEC_TEST_SECRET" not in c.stdout
    assert c.stdout.splitlines()[-1] == f"{2 << 30} 0"


def test_run_bounded_memory_limit_stops_a_blowup(tmp_path):
    c = run_bounded(
        [sys.executable, "-c", "x = bytearray(3 << 30)"],
        cwd=tmp_path,
        env={"PATH": os.environ["PATH"]},
        timeout_s=20,
        limits=Rlimits(address_space=1 << 30),
        max_output=4096,
    )
    assert c.returncode != 0 and "MemoryError" in c.stderr


def test_run_bounded_keeps_the_tail_of_long_output(tmp_path):
    c = run_bounded(
        [sys.executable, "-c", "print('a' * 5000 + 'END')"],
        cwd=tmp_path,
        env={},
        timeout_s=20,
        limits=Rlimits(),
        max_output=100,
    )
    assert len(c.stdout) == 100 and c.stdout.rstrip().endswith("END")


def test_scrub_removes_server_paths_and_ansi():
    raw = "\x1b[31mError:\x1b[0m parsing /opt/warpspec/user/spec/Spec.tla at line 3\n  in /root/.cargo/x/y.rs"
    assert scrub(raw, 1000) == "Error: parsing Spec.tla at line 3\n  in y.rs"
    assert scrub("x" * 50, 10) == "..." + "x" * 10


# ---- output parsing ----


def done(rc=0, out="", err="", timed_out=False) -> Completed:
    return Completed(rc, out, err, timed_out, 5)


def test_parse_run_reads_every_outcome():
    ok = json.dumps({"distinct": 3, "generated_all": 4, "depth": 2, "extra": {"device": "NVIDIA L40S"}})
    assert parse_run(done(out=ok), 10, "fallback") == RunOutcome("ok", 10, "NVIDIA L40S", counts=(3, 4, 2))
    assert parse_run(done(1, err="Error: checker error: invariant violated: TypeOK"), 10, "G") == RunOutcome(
        "invariant", 10, "G", invariant_name="TypeOK"
    )
    assert parse_run(done(1, err="\x1b[31mError:\x1b[0m checker error: deadlock\n"), 10, "G").status == "deadlock"
    both = parse_run(done(1, err="checker error: invariant violated: Inv, table full"), 10, "G")
    assert both.status == "error" and both.error == "invariant violated: Inv, table full"
    # the host's real stderr for specs/regress/MemoChecks.cfg, which TLC also fails to evaluate
    memo = (
        "Error: \n   0: \x1b[91mchecker error: error evaluating invariant Inv\x1b[0m\n\nLocation:\n"
        "   \x1b[35msrc/main.rs\x1b[0m:\x1b[35m246\x1b[0m\n\nBacktrace omitted.\n"
        "Run with RUST_BACKTRACE=full to include source snippets.\n"
    )
    assert parse_run(done(1, err=memo), 1, None) == RunOutcome("error", 1, None, error="error evaluating invariant Inv")
    assert "60 s" in parse_run(done(-9, timed_out=True), 60000, "G").error
    assert parse_run(done(-11), 1, "G").error == "the GPU run stopped with SIGSEGV"
    assert parse_run(done(0, out="not json"), 1, "G").error == "the GPU run printed no result"


# ---- the build sequence, with a faked toolchain ----


class FakeToolchain:
    """Stands in for run_bounded: records each command and plays the step's scripted result"""

    def __init__(self, layout: Layout, **results: Completed):
        self.layout = layout
        self.results = results
        self.calls: list[tuple[str, list[str], dict]] = []

    def __call__(self, cmd, *, cwd, env, timeout_s, limits, max_output):
        step = "gen" if cmd[0].endswith("tla-gpu-gen") else "ptx" if cmd[0].endswith("xtask") else "host"
        self.calls.append((step, list(cmd), dict(env)))
        r = self.results.get(step, done())
        if r.returncode == 0 and not r.timed_out:
            if step == "gen":
                # the generator reads the files the pipeline wrote
                assert (pathlib.Path(cwd) / "Spec.tla").read_text() == SPEC
                self.layout.model.write_text("// model\n" * int(self.results.get("model_lines", done(out="1")).stdout))
            elif step == "ptx":
                self.layout.built_ptx.write_text(".version 8.7\n")
            else:
                self.layout.host_bin.parent.mkdir(parents=True, exist_ok=True)
                self.layout.host_bin.write_bytes(b"\x7fELF host")
        return r


@pytest.fixture
def layout(tmp_path) -> Layout:
    lay = Layout(tmp_path / "w")
    (lay.src / "kernels/ptx").mkdir(parents=True)
    (lay.src / "host").mkdir(parents=True)
    lay.user.mkdir(parents=True)
    return lay


def test_compile_runs_gen_ptx_host_in_order(layout):
    tc = FakeToolchain(layout)
    out = compile_model(req(), layout, base_env={"PATH": "/bin", "MODAL_AUTH_TOKEN": "s"}, run=tc)
    assert isinstance(out, Built) and out.binary == b"\x7fELF host"
    assert [c[0] for c in tc.calls] == ["gen", "ptx", "host"]
    assert all("MODAL_AUTH_TOKEN" not in c[2] for c in tc.calls)
    # the host embeds the sm_120 file name, so the sm_89 PTX is copied over it
    assert layout.embedded_ptx.read_text() == ".version 8.7\n"


def test_compile_keeps_the_generators_notes_scrubbed(layout):
    err = (
        "/opt/warpspec/user/model.rs: 4 words, 45 slots\n"
        '\x1b[33mnote: ASSUME Assert(FALSE, "x") at /opt/warpspec/user/spec/Spec.tla not checked\x1b[0m\n'
        "note: SAFETY ONLY: PROPERTY Live not checked (--skip-liveness)\n"
        "warning: not a note\n"
    )
    out = compile_model(req(), layout, base_env={}, run=FakeToolchain(layout, gen=done(err=err)))
    assert isinstance(out, Built)
    assert out.notes == (
        "SAFETY ONLY: PROPERTY Live not checked (--skip-liveness)",
        'ASSUME Assert(FALSE, "x") at Spec.tla not checked',
    )


def test_compile_warns_when_the_generators_notes_were_cut(layout):
    cut = Completed(0, "", "...9999}\nnote: PROPERTY P checked as an invariant\n", False, 5, stderr_cut=True)
    out = compile_model(req(), layout, base_env={}, run=FakeToolchain(layout, gen=cut))
    assert isinstance(out, Built) and out.notes == (pipeline.NOTES_CUT, "PROPERTY P checked as an invariant")


def test_generator_notes_never_lose_what_was_left_unchecked():
    skipped = "SAFETY ONLY: PROPERTY " + ", ".join(f"Prop{i}" for i in range(300)) + " not checked (--skip-liveness)"
    assumes = [f"ASSUME A{i} at Spec.tla not checked" for i in range(70)]
    other = ["PROPERTY Safe is []P with P a state predicate, checked as an invariant"]
    stderr = "".join(f"note: {n}\n" for n in [*other, *assumes, skipped])
    notes = pipeline.generator_notes(stderr)
    # every note fits the response, so the run's result is never refused for its notes
    resp = CheckResponse(
        status="ok",
        job_id="j",
        distinct=1,
        generated=1,
        depth=0,
        elapsed_ms=0,
        compile_ms=0,
        gpu_ms=0,
        cached=False,
        notes=list(notes),
    )
    assert len(resp.notes) == 64
    # the overlong summary keeps its head and its tail
    assert notes[0].startswith("SAFETY ONLY: PROPERTY Prop0, ") and notes[0].endswith("not checked (--skip-liveness)")
    assert len(notes[0]) == 1000
    assert list(notes[1:63]) == assumes[:62]
    # the 8 ASSUMEs and 1 other note left out are counted in an entry the CLI reads as an unchecked ASSUME
    assert (
        notes[63]
        == "ASSUME entries: 8 more not checked, and 1 other notes, not listed (a response carries at most 64 notes)"
    )
    assert pipeline.generator_notes("note: a\nnote: b\n") == ("a", "b")
    # a note can be cut off the front of the generator's stderr, so a cut stderr warns instead
    assert pipeline.generator_notes("1, 2, 3}\nnote: b\n", cut=True) == (pipeline.NOTES_CUT, "b")


def test_run_bounded_says_when_it_cut_stderr(tmp_path):
    def run(n):
        return run_bounded(
            [sys.executable, "-c", f"import sys; sys.stderr.write('x' * {n})"],
            cwd=tmp_path,
            env={},
            timeout_s=10,
            limits=Rlimits(),
            max_output=100,
        )

    assert not run(100).stderr_cut
    cut = run(101)
    assert cut.stderr_cut and cut.stderr == "x" * 100


def test_untrusted_results_are_parsed_back_from_plain_data():
    built = Built(b"\x7fELF", 12, ("ASSUME A not checked",))
    refused = Refused("unsupported", "VIEW is refused", 3, True)
    for o in (built, refused):
        assert pipeline.compile_from_wire(pipeline.compile_to_wire(o)) == o
    run = RunOutcome("ok", 900, "NVIDIA L40S", counts=(3, 4, 2))
    inv = RunOutcome("invariant", 5, "G", invariant_name="TypeOK")
    for r in (run, inv):
        assert pipeline.run_from_wire(pipeline.run_to_wire(r)) == r
    bad_compiles = [
        None,
        {**pipeline.compile_to_wire(built), "extra": 1},
        {**pipeline.compile_to_wire(built), "binary": "text"},
        {**pipeline.compile_to_wire(built), "notes": [1]},
        {**pipeline.compile_to_wire(built), "compile_ms": True},
        {**pipeline.compile_to_wire(refused), "status": "ok"},
        {**pipeline.compile_to_wire(refused), "cacheable": 1},
    ]
    for d in bad_compiles:
        with pytest.raises(ValueError):
            pipeline.compile_from_wire(d)
    bad_runs = [
        [],
        {**pipeline.run_to_wire(run), "status": "pwned"},
        {**pipeline.run_to_wire(run), "counts": [1, 2]},
        {**pipeline.run_to_wire(run), "counts": [1, 2, -3]},
        {**pipeline.run_to_wire(run), "gpu_model": 7},
    ]
    for d in bad_runs:
        with pytest.raises(ValueError):
            pipeline.run_from_wire(d)


@pytest.mark.parametrize(
    "step,result,status,cacheable,needle",
    [
        (
            "gen",
            done(1, err="Error: unsupported operator \\o at /opt/warpspec/user/spec/Spec.tla"),
            "unsupported",
            True,
            "unsupported operator \\o at Spec.tla",
        ),
        ("gen", done(-9, timed_out=True), "unsupported", False, "generator ran past 30 s"),
        ("gen", done(-6), "unsupported", True, "SIGABRT"),
        ("ptx", done(101, err="error[E0308]: mismatched types"), "error", False, "PTX build failed"),
        ("ptx", done(-9, timed_out=True), "unsupported", False, "PTX build ran past 90 s"),
        ("host", done(101, err="linker failed"), "error", False, "host build failed: linker failed"),
        ("host", done(-9, timed_out=True), "unsupported", False, "host build ran past 90 s"),
    ],
)
def test_compile_refusals(layout, step, result, status, cacheable, needle):
    tc = FakeToolchain(layout, **{step: result})
    out = compile_model(req(), layout, base_env={"PATH": "/bin"}, run=tc)
    assert isinstance(out, Refused) and (out.status, out.cacheable) == (status, cacheable)
    assert needle in out.error and "/opt/warpspec" not in out.error
    steps = ["gen", "ptx", "host"]
    assert [c[0] for c in tc.calls] == steps[: steps.index(step) + 1]


def test_compile_refuses_an_oversized_model_before_building(layout):
    tc = FakeToolchain(layout, model_lines=done(out="200"))
    out = compile_model(req(), layout, Limits(max_model_bytes=1000), base_env={}, run=tc)
    assert isinstance(out, Refused) and out.status == "unsupported" and "at most 1000" in out.error
    assert [c[0] for c in tc.calls] == ["gen"]


def test_forbidden_constructs_catch_injection_and_spare_real_models():
    injected = '//! - 0: A("\npub const LEAK: &str = include_str!("/etc/hostname");\n//")\n'
    assert pipeline.forbidden_constructs(injected) == ["include_str!"]
    sneaky = '#![no_implicit_prelude]\nfn f() { ::std::process::exit(1) }\n#[path = "/etc"] mod m;\nenv !("X")'
    assert pipeline.forbidden_constructs(sneaky) == ["std", "#[path", "mod", "env!", "#!["]
    # the generator's inline modules pass; anything near them that climbs or loads a file doesn't
    emitted = "pub mod trace {\n    use super::{State, W};\n    use core::fmt::{self, Write};\n}\n"
    assert pipeline.forbidden_constructs(emitted) == []
    climbing = "pub mod live {\n    use super::super::Instant;\n    mod m;\n    use core::ptr;\n}\n"
    assert pipeline.forbidden_constructs(climbing) == ["super::super", "mod", "core"]
    # spec variables named like crates are data in the generated name table, but only there
    names = 'pub const VAR_NAMES: &[&str] = &["unsat", "alloc", "std"];\n'
    assert pipeline.forbidden_constructs(names) == []
    smuggled = 'pub const VAR_NAMES: &[&str] = &["a"]; use std::fs;\n'
    assert pipeline.forbidden_constructs(smuggled) == ["std"]
    # and so are action and invariant names, written with `{:?}` so quotes inside are escaped
    tables = 'pub const SLOT_NAMES: &[&str] = &["alloc", "Send(\\"std\\")"];\npub const INVARIANT_NAMES: &[&str] = &["core"];\n'
    assert pipeline.forbidden_constructs(tables) == []
    # in rust `"a\"]; ..."` is one literal, while `"a\\"` ends at its second quote and leaves code after it
    assert pipeline.forbidden_constructs('pub const SLOT_NAMES: &[&str] = &["a\\"]; use std::fs; //"];\n') == []
    escaped = 'pub const SLOT_NAMES: &[&str] = &["a\\\\"]; use std::fs;\n'
    assert pipeline.forbidden_constructs(escaped) == ["std"]
    # comment lines may name anything, and a form feed doesn't end a rust line comment; code before
    # a trailing comment, and a line indented with anything but spaces and tabs, is still scanned
    table = "//! - alloc: [3 keys -> subset of 2 values]\n    // std::env\nfn f() {}\n"
    assert pipeline.forbidden_constructs(table) == []
    assert pipeline.forbidden_constructs("let a = 1; // alloc\n") == ["alloc"]
    assert pipeline.forbidden_constructs('// x\x0cinclude!("y")\n\u00a0// env!()\n') == ["env!"]
    models = sorted((REPO / "model/gen").glob("*.rs"))
    assert models, "the committed generated models"
    for m in models:
        assert pipeline.forbidden_constructs(m.read_text()) == [], m.name


def test_compile_refuses_an_injected_model(layout):
    class Injecting(FakeToolchain):
        def __call__(self, cmd, **kw):
            r = super().__call__(cmd, **kw)
            if self.calls[-1][0] == "gen":
                self.layout.model.write_text('//! - 0: A("\nconst X: &str = include_bytes!("/proc/self/environ");\n')
            return r

    tc = Injecting(layout)
    out = compile_model(req(), layout, base_env={}, run=tc)
    assert isinstance(out, Refused) and out.status == "unsupported" and "include_bytes!" in out.error
    assert [c[0] for c in tc.calls] == ["gen"]


def test_checks_properties_reads_the_generated_live_flag():
    assert pipeline.checks_properties("pub mod live {\n    pub const ON: bool = true;\n}\n")
    assert not pipeline.checks_properties("pub mod live {\n    pub const ON: bool = false;\n}\n")
    # an injected comment line can only make the service refuse more
    assert not pipeline.checks_properties("//! pub const ON: bool = true;\n")
    models = sorted((REPO / "model/gen").glob("*.rs"))
    assert models and not any(pipeline.checks_properties(m.read_text()) for m in models)


def test_compile_refuses_a_model_with_properties_before_building(layout):
    class Live(FakeToolchain):
        def __call__(self, cmd, **kw):
            r = super().__call__(cmd, **kw)
            if self.calls[-1][0] == "gen":
                self.layout.model.write_text("pub mod live {\n    pub const ON: bool = true;\n}\n")
            return r

    tc = Live(layout)
    out = compile_model(req(), layout, base_env={}, run=tc)
    assert isinstance(out, Refused) and (out.status, out.cacheable) == ("unsupported", True)
    assert "--skip-liveness" in out.error
    assert [c[0] for c in tc.calls] == ["gen"]


def test_write_spec_refuses_a_name_the_protocol_would_not_parse(layout):
    bad = CheckRequest.model_construct(
        root_module="Spec", cfg_name="Spec.cfg", files={"../escape.tla": "x"}, options=Options()
    )
    with pytest.raises(ValueError):
        pipeline.write_spec(layout, bad)
    assert not (layout.user / "escape.tla").exists()


# ---- the cache and a whole check ----


def test_cache_round_trips_and_checks_integrity(tmp_path):
    commits = []
    cache = ArtifactCache(tmp_path, commit=lambda: commits.append(1))
    k = compile_key(req(), "rev")
    assert cache.load(k) is None
    assert cache.store(k, Built(b"bin", 1234, ("ASSUME A not checked",))) and commits == [1]
    assert cache.load(k) == Built(b"bin", 1234, ("ASSUME A not checked",))
    assert not cache.store(k, Built(b"other", 1))
    (tmp_path / f"v{pipeline.CACHE_FORMAT}" / k[:2] / k / "host").write_bytes(b"tampered")
    assert cache.load(k) is None
    k2 = compile_key(req(), "rev2")
    assert not cache.store(k2, Refused("error", "PTX build failed", 5, cacheable=False))
    assert cache.load(k2) is None
    assert cache.store(k2, Refused("unsupported", "no ENABLED", 5, cacheable=True))
    assert cache.load(k2) == Refused("unsupported", "no ENABLED", 5, True)
    with pytest.raises(ValueError):
        cache.load("../../etc")


def test_run_check_builds_once_then_hits_the_cache(tmp_path):
    builds, runs = [], []

    def build(r):
        builds.append(r)
        return Built(b"bin", 42000, ("ASSUME A not checked",))

    def run(tier, binary, opts):
        runs.append((tier, binary, opts.slots))
        return RunOutcome("ok", 900, "NVIDIA H100", counts=(3, 4, 2))

    cache = ArtifactCache(tmp_path)
    r = req(options={"gpu_tier": "h100", "slots": 1 << 20})
    first = run_check(r, "fc-1", cache, "rev", build, run)
    second = run_check(r, "fc-2", cache, "rev", build, run)
    assert len(builds) == 1 and runs == [("h100", b"bin", 1 << 20)] * 2
    assert (first.cached, first.compile_ms, second.cached, second.compile_ms) == (False, 42000, True, 0)
    assert second.wire()["distinct"] == 3 and second.job_id == "fc-2" and second.gpu_ms == 900
    # the generator's notes come back on a cache hit too
    assert first.wire()["notes"] == second.wire()["notes"] == ["ASSUME A not checked"]


def test_a_failing_cache_write_still_runs_the_check(tmp_path):
    def broken_commit():
        raise OSError("volume full")

    cache = ArtifactCache(tmp_path, commit=broken_commit)
    resp = run_check(
        req(),
        "fc-4",
        cache,
        "rev",
        lambda r: Built(b"bin", 100),
        lambda tier, binary, opts: RunOutcome("ok", 900, "NVIDIA L40S", counts=(1, 1, 0)),
    )
    assert (resp.status, resp.distinct, resp.compile_ms) == ("ok", 1, 100)
    assert not list((tmp_path / "tmp").iterdir())


def test_prune_drops_old_entries_then_the_oldest_over_the_byte_limit(tmp_path):
    cache = ArtifactCache(tmp_path)
    keys = [compile_key(req(), f"rev{i}") for i in range(4)]
    day = 86400.0
    for i, k in enumerate(keys):
        assert cache.store(k, Built(b"x" * 1000, 1))
        meta = tmp_path / f"v{pipeline.CACHE_FORMAT}" / k[:2] / k / "meta.json"
        os.utime(meta, (i * day, i * day))
    (tmp_path / "v1" / "aa").mkdir(parents=True)
    stale_tmp = tmp_path / "tmp" / "stale"
    stale_tmp.mkdir()
    os.utime(stale_tmp, (0, 0))
    # at day 10 with a 9.5-day limit, key 0 is too old; 2,500 bytes then fits two of the other three
    out = cache.prune(max_bytes=2500, max_age_s=9.5 * day, now=10 * day)
    assert [cache.load(k) is not None for k in keys] == [False, False, True, True]
    assert out["removed"] == 2 and out["kept"] == 2 and out["bytes"] < 2500
    assert not (tmp_path / "v1").exists() and not stale_tmp.exists()


def test_run_check_reports_a_refusal_without_a_gpu(tmp_path):
    def run(*_):
        raise AssertionError("no GPU run for a refused build")

    resp = run_check(
        req(),
        "fc-3",
        ArtifactCache(tmp_path),
        "rev",
        lambda r: Refused("unsupported", "VIEW is refused", 300, True),
        run,
    )
    assert resp.wire() == {
        "status": "unsupported",
        "job_id": "fc-3",
        "distinct": None,
        "generated": None,
        "depth": None,
        "elapsed_ms": resp.elapsed_ms,
        "compile_ms": 300,
        "gpu_ms": 0,
        "cached": False,
        "gpu_model": None,
        "error": "VIEW is refused",
    }


# ---- image baking ----


def test_user_kernels_lib_rewrites_the_real_kernel_crate():
    lib = (REPO / "kernels/src/lib.rs").read_text()
    out = pipeline.user_kernels_lib(lib, pathlib.Path("/opt/warpspec/user/model.rs"))
    assert "macro_rules! gen_kernels" in out
    assert out.count("\ngen_kernels! {") == 1
    assert (
        'user => "/opt/warpspec/user/model.rs": user_seed, user_expand, user_expand_inline, user_filter, user_vinsert;'
        in out
    )
    assert "ewd998_n3_seed" not in out
    with pytest.raises(ValueError):
        pipeline.user_kernels_lib(out + out[out.index("\ngen_kernels! {") :], pathlib.Path("/m.rs"))


def test_user_models_rs_names_one_model():
    assert pipeline.user_models_rs(pathlib.Path("/opt/warpspec/user/model.rs")).endswith(
        'models! {\n    user => "/opt/warpspec/user/model.rs",\n}\n'
    )

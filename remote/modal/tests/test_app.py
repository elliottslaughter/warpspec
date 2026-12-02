"""app.py's Modal definitions, built locally without contacting Modal"""

from __future__ import annotations

import importlib.util
import pathlib
import re
import shutil
import sys

import pytest

modal = pytest.importorskip("modal")
HERE = pathlib.Path(__file__).resolve().parents[1]


def load_app(path: pathlib.Path = HERE / "app.py"):
    spec = importlib.util.spec_from_file_location("warpspec_app", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def test_app_defines_every_function_with_untrusted_ones_locked_down():
    app = load_app()
    assert app.app.name == "warpspec-remote"
    for name in ("build_model", "run_l40s", "run_h100", "check_job", "api"):
        assert isinstance(getattr(app, name), modal.Function), name
    assert app.UNTRUSTED == {
        "block_network": True,
        "restrict_modal_access": True,
        "single_use_containers": True,
        "allow_pickle": False,
    }
    assert set(app.RUNNERS) == {"l40s", "h100"}
    # the time budgets of remote/README.md
    assert (app.LIMITS.gen_timeout_s, app.LIMITS.ptx_timeout_s, app.LIMITS.gpu_timeout_s) == (30, 90, 60)
    assert app.SYNC_WAIT_S < 150
    assert re.fullmatch(r"[0-9a-f]{40}(-dirty)?\+cm\.[0-9a-f]{16}", app.GENERATOR_VERSION)
    assert app.prune_cache.__class__ is modal.Function


def test_containers_import_the_app_without_a_checkout_or_fastapi(tmp_path, monkeypatch):
    # a container runs app.py as /root/app.py with no checkout around it, and only the web image
    # has FastAPI
    shutil.copy(HERE / "app.py", tmp_path / "app.py")
    monkeypatch.setattr(modal, "is_local", lambda: False)
    monkeypatch.setenv("WARPSPEC_GENERATOR_VERSION", "abc123+cm.0011")
    monkeypatch.setitem(sys.modules, "fastapi", None)
    monkeypatch.delitem(sys.modules, "warpspec_remote.web", raising=False)
    app = load_app(tmp_path / "app.py")
    assert app.GENERATOR_VERSION == "abc123+cm.0011" and app.REPO == pathlib.Path("/")
    assert not hasattr(app, "create_app")
    # and without the baked-in version a container refuses to start
    monkeypatch.delenv("WARPSPEC_GENERATOR_VERSION")
    with pytest.raises(KeyError):
        load_app(tmp_path / "app.py")


def test_image_pins_match_the_lockfile():
    app = load_app()
    lock = (HERE / "uv.lock").read_text()
    for pin in (app.PYDANTIC, app.FASTAPI):
        name, version = re.fullmatch(r"([a-z]+)(?:\[\w+\])?==(.+)", pin).groups()
        assert f'name = "{name}"\nversion = "{version}"' in lock, pin


def test_untrusted_functions_and_check_job_never_take_a_pickle(monkeypatch):
    seen = {}
    real = modal.App.function

    def recording(self, *args, **kw):
        wrap = real(self, *args, **kw)

        def decorate(f):
            # the web function arrives wrapped by its other decorators, and isn't checked here
            seen[getattr(f, "__name__", None)] = kw
            return wrap(f)

        return decorate

    monkeypatch.setattr(modal.App, "function", recording)
    load_app()
    for name in ("build_model", "run_l40s", "run_h100", "check_job"):
        assert seen[name].get("allow_pickle") is False, name
    for name in ("build_model", "run_l40s", "run_h100"):
        assert seen[name]["block_network"] and seen[name]["restrict_modal_access"], name


@pytest.mark.parametrize(
    "raised,expected",
    [
        (modal.exception.FunctionCallError("ValueError('not a compile outcome')"), "JobFailed"),
        (modal.exception.InternalFailure("container died"), "JobFailed"),
        (modal.exception.FunctionTimeoutError("600 s"), "JobTimedOut"),
        (modal.exception.OutputExpiredError("gone"), "JobNotFound"),
        (modal.exception.TimeoutError("still running"), None),
    ],
)
def test_the_backend_tells_a_crashed_job_from_one_still_running(monkeypatch, raised, expected):
    app = load_app()

    class Call:
        def get(self, timeout):
            raise raised

    monkeypatch.setattr(modal.FunctionCall, "from_id", staticmethod(lambda job_id: Call()))
    if expected is None:
        assert app.ModalBackend().result("fc-1", 0) is None
    else:
        with pytest.raises(getattr(app, expected)):
            app.ModalBackend().result("fc-1", 0)

"""The backend's HTTP surface with an in-memory Backend"""

from __future__ import annotations

import json

import pytest
from fastapi.testclient import TestClient

from warpspec_remote.protocol import CheckRequest, CheckResponse
from warpspec_remote.web import JobFailed, JobNotFound, JobTimedOut, create_app

TOKEN = "tok-123"
AUTH = {"authorization": f"Bearer {TOKEN}"}
BODY = {"root_module": "Spec", "cfg_name": "Spec.cfg", "files": {"Spec.tla": "x", "Spec.cfg": "y"}}


class FakeBackend:
    def __init__(self, finish_after_polls: int = 0):
        self.submitted: list[CheckRequest] = []
        self.polls = 0
        self.finish_after_polls = finish_after_polls

    def submit(self, req: CheckRequest) -> str:
        self.submitted.append(req)
        return "fc-job1"

    def result(self, job_id: str, timeout_s: float) -> CheckResponse | None:
        if job_id != "fc-job1":
            raise JobNotFound(job_id)
        self.polls += 1
        if self.polls <= self.finish_after_polls:
            return None
        return CheckResponse(
            status="invariant",
            job_id=job_id,
            elapsed_ms=5,
            compile_ms=1,
            gpu_ms=2,
            cached=True,
            gpu_model="NVIDIA L40S",
            invariant_name="TypeOK",
        )


def client(backend=None, token=TOKEN) -> TestClient:
    return TestClient(
        create_app(token, backend or FakeBackend(), "rev-abc", sync_wait_s=0.01, poll_after_ms=1500),
        raise_server_exceptions=False,
    )


def test_health_needs_no_token():
    r = client().get("/v1/health")
    assert r.status_code == 200
    assert r.json() == {"status": "ok", "protocol": 1, "component": "backend", "generator_version": "rev-abc"}


@pytest.mark.parametrize("headers", [{}, {"authorization": "Bearer wrong"}, {"authorization": TOKEN}])
def test_check_needs_the_token(headers):
    backend = FakeBackend()
    r = client(backend).post("/v1/check", json=BODY, headers=headers)
    assert r.status_code == 401 and r.json()["error"]["code"] == "unauthorized"
    assert backend.submitted == []


def test_an_empty_configured_token_authorizes_nobody():
    r = client(token="").post("/v1/check", json=BODY, headers={"authorization": "Bearer "})
    assert r.status_code == 401


def test_check_answers_a_finished_job():
    backend = FakeBackend()
    r = client(backend).post("/v1/check", json=BODY, headers=AUTH)
    assert r.status_code == 200
    assert r.json() == {
        "status": "invariant",
        "job_id": "fc-job1",
        "distinct": None,
        "generated": None,
        "depth": None,
        "elapsed_ms": 5,
        "compile_ms": 1,
        "gpu_ms": 2,
        "cached": True,
        "gpu_model": "NVIDIA L40S",
        "invariant_name": "TypeOK",
    }
    assert backend.submitted[0].root_module == "Spec"


def test_a_slow_check_becomes_a_job_to_poll():
    backend = FakeBackend(finish_after_polls=2)
    c = client(backend)
    r = c.post("/v1/check", json=BODY, headers=AUTH)
    assert r.status_code == 202 and r.json() == {"job_id": "fc-job1", "state": "pending", "poll_after_ms": 1500}
    assert c.get("/v1/jobs/fc-job1", headers=AUTH).status_code == 202
    r = c.get("/v1/jobs/fc-job1", headers=AUTH)
    assert r.status_code == 200 and r.json()["invariant_name"] == "TypeOK"


def test_a_check_past_the_backend_limit_is_a_504_on_submit_and_poll():
    class TimingOut(FakeBackend):
        def result(self, job_id, timeout_s):
            raise JobTimedOut(job_id)

    c = client(TimingOut())
    expected = {"error": {"code": "upstream_timeout", "message": "the check ran past the backend's time limit"}}
    r = c.post("/v1/check", json=BODY, headers=AUTH)
    assert (r.status_code, r.json()) == (504, expected)
    r = c.get("/v1/jobs/fc-job1", headers=AUTH)
    assert (r.status_code, r.json()) == (504, expected)


def test_a_crashed_job_is_told_apart_from_an_unhandled_error():
    class Crashing(FakeBackend):
        def result(self, job_id, timeout_s):
            raise JobFailed(job_id)

    c = client(Crashing())
    expected = {"error": {"code": "job_failed", "message": "the check failed on the backend"}}
    for r in (c.post("/v1/check", json=BODY, headers=AUTH), c.get("/v1/jobs/fc-job1", headers=AUTH)):
        assert (r.status_code, r.json()) == (500, expected)


@pytest.mark.parametrize("path,status", [("/v1/jobs/fc-nope", 404), ("/v1/jobs/bad.id", 404), ("/v1/nothing", 404)])
def test_unknown_jobs_and_routes_are_404s(path, status):
    r = client().get(path, headers=AUTH)
    assert r.status_code == status and r.json()["error"]["code"] == "not_found"


def test_jobs_need_the_token():
    assert client().get("/v1/jobs/fc-job1").status_code == 401


def test_wrong_method_is_405():
    r = client().get("/v1/check", headers=AUTH)
    assert r.status_code == 405 and r.json()["error"]["code"] == "method_not_allowed"


@pytest.mark.parametrize(
    "raw,needle",
    [
        (b"{not json", "not JSON"),
        (json.dumps({**BODY, "files": {"../x.tla": "", "Spec.cfg": ""}}).encode(), "files"),
        (json.dumps([1, 2]).encode(), "Input should be"),
        (json.dumps({**BODY, "options": {"gpu_tier": "a100"}}).encode(), "gpu_tier"),
    ],
)
def test_bad_bodies_are_400s(raw, needle):
    backend = FakeBackend()
    r = client(backend).post("/v1/check", content=raw, headers={**AUTH, "content-type": "application/json"})
    assert r.status_code == 400 and r.json()["error"]["code"] == "bad_request"
    assert needle in r.json()["error"]["message"]
    assert backend.submitted == []


def test_oversized_bodies_are_413s_before_parsing():
    big = json.dumps({**BODY, "files": {"Spec.tla": "x" * (600 * 1024), "Spec.cfg": ""}}).encode()
    r = client().post("/v1/check", content=big, headers={**AUTH, "content-type": "application/json"})
    assert r.status_code == 413 and r.json()["error"]["code"] == "payload_too_large"


def test_a_backend_crash_is_a_500_without_details():
    class Broken(FakeBackend):
        def submit(self, req):
            raise RuntimeError("modal said /secret/path")

    r = client(Broken()).post("/v1/check", json=BODY, headers=AUTH)
    assert r.status_code == 500 and r.json() == {"error": {"code": "internal", "message": "the backend failed"}}

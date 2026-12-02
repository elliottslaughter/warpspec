"""The backend's HTTP surface: /v1/health, /v1/check and /v1/jobs/{id}, behind a bearer token

The app takes a `Backend` that submits and looks up jobs, so tests drive it without Modal"""

from __future__ import annotations

import hmac
import json
import logging
from typing import Protocol

from fastapi import FastAPI, Request
from fastapi.responses import JSONResponse
from pydantic import ValidationError
from starlette.concurrency import run_in_threadpool
from starlette.exceptions import HTTPException as StarletteHTTPException

from .protocol import JOB_ID_RE, MAX_BODY_BYTES, PROTOCOL_VERSION, CheckRequest, CheckResponse, error_body

log = logging.getLogger("warpspec_remote")


class JobNotFound(Exception):
    """No job has this id, or its result has expired"""


class JobTimedOut(Exception):
    """The job ran past the backend's own time limit, so how much it used is unknown"""


class JobFailed(Exception):
    """The job crashed and will never answer, so how much it used is unknown"""


class Backend(Protocol):
    def submit(self, req: CheckRequest) -> str:
        """Starts a check and returns its job id"""
        ...

    def result(self, job_id: str, timeout_s: float) -> CheckResponse | None:
        """The finished check, or None if it is still running after `timeout_s`; raises JobNotFound,
        JobTimedOut or JobFailed"""
        ...


def _err(status: int, code: str, message: str) -> JSONResponse:
    return JSONResponse(error_body(code, message), status_code=status)


_HTTP_CODES = {
    400: "bad_request",
    401: "unauthorized",
    404: "not_found",
    405: "method_not_allowed",
    413: "payload_too_large",
}


_TIMED_OUT = (504, "upstream_timeout", "the check ran past the backend's time limit")
# a distinct code, so the gateway can tell a job that is gone from a backend that failed to answer
_FAILED = (500, "job_failed", "the check failed on the backend")


def _pending(job_id: str, poll_after_ms: int) -> JSONResponse:
    return JSONResponse({"job_id": job_id, "state": "pending", "poll_after_ms": poll_after_ms}, status_code=202)


async def _read_limited(request: Request, limit: int) -> bytes | None:
    """The body, or None once it passes `limit` bytes"""
    declared = request.headers.get("content-length")
    if declared is not None and (not declared.isdigit() or int(declared) > limit):
        return None
    buf = bytearray()
    async for chunk in request.stream():
        buf += chunk
        if len(buf) > limit:
            return None
    return bytes(buf)


def create_app(
    auth_token: str, backend: Backend, generator_version: str, sync_wait_s: float = 110, poll_after_ms: int = 2000
) -> FastAPI:
    app = FastAPI(docs_url=None, redoc_url=None, openapi_url=None)
    expected = f"Bearer {auth_token}".encode()

    def authorized(request: Request) -> bool:
        # an empty token would accept "Bearer ", so no token means nobody is authorized
        got = request.headers.get("authorization", "").encode()
        return bool(auth_token) and hmac.compare_digest(got, expected)

    @app.exception_handler(StarletteHTTPException)
    async def _http(_: Request, exc: StarletteHTTPException) -> JSONResponse:
        return _err(exc.status_code, _HTTP_CODES.get(exc.status_code, "internal"), str(exc.detail))

    @app.exception_handler(Exception)
    async def _any(_: Request, exc: Exception) -> JSONResponse:
        log.exception("unhandled error", exc_info=exc)
        return _err(500, "internal", "the backend failed")

    @app.get("/v1/health")
    async def health() -> dict:
        return {
            "status": "ok",
            "protocol": PROTOCOL_VERSION,
            "component": "backend",
            "generator_version": generator_version,
        }

    @app.post("/v1/check")
    async def check(request: Request) -> JSONResponse:
        if not authorized(request):
            return _err(401, "unauthorized", "missing or wrong bearer token")
        body = await _read_limited(request, MAX_BODY_BYTES)
        if body is None:
            return _err(413, "payload_too_large", f"the body exceeds {MAX_BODY_BYTES} bytes")
        try:
            req = CheckRequest.model_validate(json.loads(body))
        except (ValueError, ValidationError) as e:
            detail = (
                "; ".join(f"{'.'.join(map(str, x['loc']))}: {x['msg']}" for x in e.errors()[:5])
                if isinstance(e, ValidationError)
                else "the body is not JSON"
            )
            return _err(400, "bad_request", detail)
        job_id = await run_in_threadpool(backend.submit, req)
        try:
            done = await run_in_threadpool(backend.result, job_id, sync_wait_s)
        except JobTimedOut:
            return _err(*_TIMED_OUT)
        except JobFailed:
            return _err(*_FAILED)
        return JSONResponse(done.wire()) if done is not None else _pending(job_id, poll_after_ms)

    @app.get("/v1/jobs/{job_id}")
    async def job(job_id: str, request: Request) -> JSONResponse:
        if not authorized(request):
            return _err(401, "unauthorized", "missing or wrong bearer token")
        if not JOB_ID_RE.fullmatch(job_id):
            return _err(404, "not_found", "no such job")
        try:
            done = await run_in_threadpool(backend.result, job_id, 0)
        except JobNotFound:
            return _err(404, "not_found", "no such job")
        except JobTimedOut:
            return _err(*_TIMED_OUT)
        except JobFailed:
            return _err(*_FAILED)
        return JSONResponse(done.wire()) if done is not None else _pending(job_id, poll_after_ms)

    return app

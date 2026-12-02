"""The JSON wire protocol of remote/PROTOCOL.md, version 1

Requests are parsed once into these models at the edge, so the pipeline only ever sees file names
that cannot hold a path and options inside their bounds"""

from __future__ import annotations

import re
from typing import Annotated, Literal

from pydantic import BaseModel, ConfigDict, Field, StrictBool, StrictInt, field_validator, model_validator

PROTOCOL_VERSION = 1
MAX_BODY_BYTES = 512 * 1024
MAX_FILES = 64
MAX_NOTES = 64
MAX_NOTE_CHARS = 1000
JOB_ID_RE = re.compile(r"[A-Za-z0-9_-]{1,128}")
_MODULE_RE = re.compile(r"[A-Za-z0-9_]{1,64}")
_FILE_RE = re.compile(r"([A-Za-z0-9_]{1,64})\.(tla|cfg)")

Status = Literal["ok", "invariant", "deadlock", "error", "unsupported"]
GpuTier = Literal["l40s", "h100"]


def is_module_name(s: str) -> bool:
    """1 to 64 of [A-Za-z0-9_] with at least one letter"""
    return bool(_MODULE_RE.fullmatch(s)) and any(c.isalpha() for c in s)


def is_file_name(s: str) -> bool:
    """A module name followed by .tla or .cfg, so never a path"""
    m = _FILE_RE.fullmatch(s)
    return bool(m) and is_module_name(m.group(1))


class Options(BaseModel):
    """Generator and search options; every field is optional on the wire"""

    model_config = ConfigDict(extra="forbid", frozen=True)

    skip_liveness: StrictBool = False
    compact_buckets: Annotated[StrictInt, Field(ge=1 << 10, le=1 << 28)] | None = None
    slots: Annotated[StrictInt, Field(ge=1 << 10, le=1 << 31)] | None = None
    int_bits: Annotated[StrictInt, Field(ge=2, le=16)] | None = None
    gpu_tier: GpuTier = "l40s"


class CheckRequest(BaseModel):
    """A POST /v1/check body"""

    model_config = ConfigDict(extra="forbid", frozen=True)

    root_module: str
    cfg_name: str
    files: dict[str, str]
    options: Options = Options()

    @field_validator("root_module")
    @classmethod
    def _root(cls, v: str) -> str:
        if not is_module_name(v):
            raise ValueError("must be 1 to 64 of [A-Za-z0-9_] with at least one letter")
        return v

    @field_validator("files")
    @classmethod
    def _files(cls, v: dict[str, str]) -> dict[str, str]:
        if not 1 <= len(v) <= MAX_FILES:
            raise ValueError(f"must hold 1 to {MAX_FILES} files, not {len(v)}")
        bad = [k for k in v if not is_file_name(k)]
        if bad:
            raise ValueError(f"file names must be a module name plus .tla or .cfg: {bad[:3]}")
        return v

    @model_validator(mode="after")
    def _present(self) -> CheckRequest:
        if not self.cfg_name.endswith(".cfg") or not is_file_name(self.cfg_name):
            raise ValueError("cfg_name must be a file name ending in .cfg")
        for needed in (f"{self.root_module}.tla", self.cfg_name):
            if needed not in self.files:
                raise ValueError(f"files has no {needed}")
        return self


class CheckResponse(BaseModel):
    """A finished check, the 200 body; built only through the constructors below"""

    model_config = ConfigDict(extra="forbid", frozen=True)

    status: Status
    job_id: str
    distinct: int | None = None
    generated: int | None = None
    depth: int | None = None
    elapsed_ms: int
    compile_ms: int
    gpu_ms: int
    cached: bool
    gpu_model: str | None = None
    invariant_name: str | None = None
    error: str | None = None
    # the generator's notes, such as ASSUMEs it could not evaluate; empty when it never ran
    notes: Annotated[list[Annotated[str, Field(max_length=MAX_NOTE_CHARS)]], Field(max_length=MAX_NOTES)] = []

    @model_validator(mode="after")
    def _consistent(self) -> CheckResponse:
        counts = (self.distinct, self.generated, self.depth)
        if (self.status == "ok") != all(c is not None for c in counts) or (
            self.status != "ok" and any(c is not None for c in counts)
        ):
            raise ValueError("counts are set exactly when status is ok")
        if (self.status == "invariant") != (self.invariant_name is not None):
            raise ValueError("invariant_name is set exactly when status is invariant")
        if (self.status in ("error", "unsupported")) != (self.error is not None):
            raise ValueError("error is set exactly when status is error or unsupported")
        return self

    def wire(self) -> dict:
        """The JSON body, without the fields this status leaves out"""
        d = self.model_dump()
        for k in ("invariant_name", "error"):
            if d[k] is None:
                del d[k]
        # clients from before `notes` read its absence as no notes
        if not d["notes"]:
            del d["notes"]
        return d


def error_body(code: str, message: str) -> dict:
    """The body of every non-2xx response"""
    return {"error": {"code": code, "message": message}}

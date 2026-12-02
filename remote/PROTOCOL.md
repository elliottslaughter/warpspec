# warpspec remote wire protocol, version 1

`warpspec check --remote` sends a spec bundle to the Cloudflare Worker gateway, which checks the
caller's limits and forwards the request to the Modal backend. Both hops speak the JSON below.
The gateway forwards a request's bytes unchanged once they pass its strict decode, so the size
limit means the same at both hops.
The schemas live in three places, which must agree with this file:

| Side | Schema |
|---|---|
| Rust client | `remote/client/src/protocol.rs` |
| Worker gateway | `remote/worker/src/protocol.ts` |
| Modal backend | `remote/modal/warpspec_remote/protocol.py` |

All bodies are UTF-8 JSON. Unknown request fields are rejected; unknown response fields are
ignored, so a newer server can add fields without breaking older clients.

## Authentication

- Client to gateway: `Authorization: Bearer <WARPSPEC_API_KEY>`. Required when the gateway has
  `API_KEYS` configured, otherwise optional and ignored (callers are then limited per IP).
- Gateway to backend: `Authorization: Bearer <MODAL_AUTH_TOKEN>`, a secret shared by the Worker
  and the Modal Secret `warpspec-remote-auth`. The backend refuses every route but `/v1/health`
  without it.

## `POST /v1/check`

### Request

```json
{
  "root_module": "Spec",
  "cfg_name": "Spec.cfg",
  "files": { "Spec.tla": "---- MODULE Spec ----\n...", "Spec.cfg": "INIT Init\n...", "Helper.tla": "..." },
  "options": {
    "skip_liveness": false,
    "compact_buckets": null,
    "slots": null,
    "int_bits": null,
    "gpu_tier": "l40s"
  }
}
```

| Field | Type | Rule |
|---|---|---|
| `root_module` | string | A module name: 1 to 64 of `[A-Za-z0-9_]` with at least one letter. `files` must hold `<root_module>.tla` |
| `cfg_name` | string | A file name ending in `.cfg` that `files` holds |
| `files` | object | 1 to 64 entries. Keys are flat file names: a module name plus `.tla` or `.cfg` (no `/`, `\`, `..` or leading dot). Values are the file text |
| `options.skip_liveness` | bool | Default `false`. Passes `--skip-liveness` to the generator |
| `options.compact_buckets` | integer or null | 1,024 to 2^28. Keeps the visited set in a compact table of this many 64-byte buckets (`--compact`) |
| `options.slots` | integer or null | 1,024 to 2^31. Fingerprint-table slots (8 bytes each). Default 2^27 |
| `options.int_bits` | integer or null | 2 to 16. Bits for an integer the spec leaves unbounded. Default 5 |
| `options.gpu_tier` | `"l40s"` or `"h100"` | Default `"l40s"` |

The whole body is at most 524,288 bytes (512 KiB). `options` may be omitted, and so may each of
its fields.

### Response `200`: a finished check

```json
{
  "status": "ok",
  "job_id": "fc-01J...",
  "distinct": 1520618,
  "generated": 11238019,
  "depth": 59,
  "elapsed_ms": 4210,
  "compile_ms": 0,
  "gpu_ms": 1830,
  "cached": true,
  "gpu_model": "NVIDIA L40S"
}
```

| Field | Type | Meaning |
|---|---|---|
| `status` | `"ok"`, `"invariant"`, `"deadlock"`, `"error"` or `"unsupported"` | `ok`: every reachable state passed. `invariant`: a reachable state fails `invariant_name`. `deadlock`: a reachable state has no successor and the cfg checks deadlock. `error`: the run or the build failed (encoding overflow, full table, timeout, evaluation error). `unsupported`: the generator refused the spec or it exceeds a server bound |
| `job_id` | string | The backend's id for this check |
| `distinct`, `generated`, `depth` | integer or null | TLC's distinct states, generated states and search depth. Set when `status` is `ok`, null otherwise |
| `elapsed_ms` | integer | Backend wall time, build and search |
| `compile_ms` | integer | Time spent generating and compiling; 0 on a cache hit |
| `gpu_ms` | integer | Wall time of the GPU container's run, the part billed at GPU rates; 0 when nothing ran on a GPU |
| `cached` | bool | The compiled model came from the content-addressed cache |
| `gpu_model` | string or null | The GPU's name, null when nothing ran on a GPU |
| `invariant_name` | string | Present exactly when `status` is `invariant` |
| `error` | string | Present exactly when `status` is `error` or `unsupported`. Server paths are scrubbed. When the search itself failed, it is the host's comma-separated `checker error:` list as printed (such as `encoding overflow` or `error evaluating invariant Inv`), which `warpspec` ranks into the same exit codes as a local run; when the generator refused the spec, it is the generator's report |
| `trace` | array of strings | Reserved for counterexample traces; never sent by version 1 |
| `notes` | array of strings | The generator's notes, such as an `ASSUME` it could not evaluate (`ASSUME ... not checked`) or the `PROPERTY` entries `skip_liveness` left unchecked. At most 64, each at most 1000 characters (Unicode code points), server paths scrubbed. Skipped `PROPERTY` entries and unchecked `ASSUME`s come first; a longer note keeps its start and end, and when there are more than 64 the last note counts those left out (as an `ASSUME ... not checked` note when an `ASSUME` was among them). When the generator's output was too long to read in full, an `ASSUME ... not checked` note says some may be missing. Absent when there are none, which older backends also send |

A spec violation is a `200` with `status` other than `ok`; only gateway and backend failures use
error codes.

### Response `202`: still running

When the check outlasts the backend's synchronous wait (110 s), it answers with a job to poll:

```json
{ "job_id": "fc-01J...", "state": "pending", "poll_after_ms": 2000 }
```

## `GET /v1/jobs/{job_id}`

Answers `200` with the check response once the job has finished, or `202` with the pending body
above while it runs. The gateway only lets the caller that submitted a job poll it, and answers
`404` to anyone else and for unknown or expired jobs (kept 24 hours). A running job may be polled
at most once a second; a faster poll gets `429 rate_limited` with `Retry-After`, and the job keeps
running. A job the backend has lost (`404`), stopped at its own time limit (`504
upstream_timeout`) or that crashed (`502 upstream_error`) ends there: later polls get `404`. Any
other backend failure on a poll leaves the job running, so a later poll can still collect it.

## `GET /v1/health`

Never needs a key and never wakes a GPU.

```json
{ "status": "ok", "protocol": 1, "component": "gateway" }
```

`component` is `"gateway"` from the Worker and `"backend"` from Modal; the backend also sends
`generator_version`, the deploy fingerprint its images carry (git revision, `-dirty` for uncommitted
build inputs, and a hash of the bundled CommunityModules).

## Errors

Every non-2xx response has this body:

```json
{ "error": { "code": "rate_limited", "message": "10 checks per 60 s; retry in 12 s" } }
```

| HTTP | `code` | When |
|---|---|---|
| 400 | `bad_request` | The body is not JSON or breaks a rule above |
| 401 | `unauthorized` | Missing or unknown API key |
| 404 | `not_found` | Unknown route, or a job the caller doesn't own |
| 405 | `method_not_allowed` | Wrong method for the route |
| 413 | `payload_too_large` | The body exceeds 512 KiB |
| 429 | `rate_limited` | Too many checks in the sliding window, or a job polled within a second of its last poll |
| 429 | `too_many_in_flight` | The caller already has the maximum number of checks running |
| 429 | `budget_exhausted` | The caller's daily GPU-second budget is spent |
| 429 | `global_budget_exhausted` | The service's daily GPU-second budget is spent |
| 500 | `misconfigured` | The gateway is missing a secret or has an invalid setting |
| 500 | `internal` | An unexpected failure |
| 500 | `job_failed` | From the Modal backend only: the job crashed and will never answer. The gateway ends the job and answers `502 upstream_error` |
| 502 | `upstream_error` | The backend failed or answered something outside this protocol |
| 504 | `upstream_timeout` | The backend didn't answer within the gateway's timeout, or the check ran past the backend's own time limit |

`429` responses carry `Retry-After` in seconds.

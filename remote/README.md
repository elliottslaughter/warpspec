# warpspec remote: GPU checks without a local GPU

The service is not hosted yet: nothing here has been deployed, and the `--remote` flag exists
only in a `warpspec` built with the non-default `remote` feature
(`cargo install --path cli --features remote`, or `cargo build -p warpspec --features remote`).
It has no built-in address, so it needs `--remote-url` or `WARPSPEC_REMOTE_URL` pointing at a
gateway you deployed yourself.

`warpspec check --remote Spec.tla` sends the spec, its config and the local modules it uses to a
Cloudflare Worker, which checks the caller's limits and forwards the request to a Modal app that
generates the model, builds it for the GPU and runs it on an L40S or H100. Nothing runs, and
nothing is billed, between checks.

```
warpspec CLI ── HTTPS ──▶ Cloudflare Worker ──▶ Modal web app ──▶ check_job ──▶ build_model (CPU, 8 cores)
(remote/client)            (remote/worker)        (remote/modal)     │  ▲          └▶ run_l40s / run_h100 (GPU)
                           RateLimiterDO:                            ▼  │
                           limits, budgets, jobs                     Volume: build cache
```

| Directory | What it is |
|---|---|
| `PROTOCOL.md` | The JSON wire protocol all three parts speak |
| `SECURITY.md` | The untrusted-input review of `gen/` and the service's controls. Read it before opening the endpoint to the public; finding 1 is fixed in `gen/` (c7431ab) and the denylist stays as defense in depth |
| `client/` | `warpspec-remote-client`, the Rust crate (a member of the root workspace) that bundles a spec and calls the gateway; `cli/src/remote.rs` uses it |
| `worker/` | The Cloudflare Worker and its `RateLimiterDO` Durable Object (TypeScript, Effect) |
| `modal/` | The Modal app (`app.py`) and its Modal-free core (`warpspec_remote/`) |

## How a check runs

1. The client bundles `Spec.tla`, `Spec.cfg` (or the config given) and every `<Name>.tla` beside
   them that the spec reaches through `EXTENDS` or `INSTANCE`. A file that resolves outside the
   spec's directory through a symlink is refused. Standard modules and CommunityModules come from the server.
2. The Worker authenticates the caller (API key, or IP when no keys are configured), checks its
   sliding-window rate limit, checks it doesn't have too many checks in flight, and reserves 135 GPU-seconds
   (the most a check can be charged) against its daily budget and the service's. It forwards the
   request's bytes to Modal unchanged.
3. Modal's `api` function spawns `check_job` and waits up to 110 s for it. `check_job` looks the build up in the cache
   Volume by SHA-256 of the files, generator options, deploy fingerprint and PTX arch. On a miss
   it calls `build_model`, which runs `tla-gpu-gen` (30 s), `xtask build ptx sm_89` (90 s, from an xtask binary
   the image builds) and the host build (90 s), and it caches the binary or a refusal that will
   always repeat. A config with `PROPERTY` entries is refused as `unsupported` before any build,
   since the GPU driver checks safety only, unless the request sets `skip_liveness`. It then calls
   the GPU function for the tier, which runs `gen-gpu-bfs --no-trace` for at most 60 s.
4. A check that finishes within 110 s comes back as `200`. Otherwise the client gets `202` with a
   job id and polls `GET /v1/jobs/{id}` through the Worker, at most once a second, and the Worker
   serves the result from the Durable Object once it has seen it.
5. The Worker settles the reservation to what the check used: `gpu_ms` plus 15 s of container
   startup, plus a quarter of the build time (`COMPILE_COST_WEIGHT`). A check whose usage is
   unknown (a timeout at either hop, a job Modal lost, a malformed answer) keeps the full
   reservation.

## Deploying

Prerequisites: a Modal account with the CLI logged in (`modal token new`), a Cloudflare account
with Wrangler logged in (`npx wrangler login`), `uv`, Node 22, and a checkout of this repository
with the gitignored `third_party/CommunityModules` present, since the image copies its `modules/`.
Deploy from a clean, committed tree. `app.py` bakes a fingerprint into every image, and every cache key
includes it: `git rev-parse HEAD`, `-dirty` when `Cargo.toml`, `Cargo.lock`, `gen/`, `host/`,
`kernels/`, `model/`, `xtask/` or `remote/modal/` has uncommitted changes, and a hash of the CommunityModules the image copies. A
container without the fingerprint refuses to start.

### 1. The shared secret

```bash
TOKEN=$(openssl rand -hex 32)
modal secret create warpspec-remote-auth MODAL_AUTH_TOKEN="$TOKEN"
```

### 2. The Modal app

```bash
cd remote/modal
uv sync
uv run modal deploy app.py
curl -s https://<workspace>--warpspec-remote.modal.run/v1/health
```

The first deploy builds the image: CUDA 12.8 devel, LLVM 21, Rust 1.100.0 and 1.99.1, the xtask
binary, cargo-oxide at the pinned `NVIDIA/cuda-rust` revision (`xtask build install-oxide`), the
generator (with the root workspace's manifest and members, since it is one of them), and one
warm-up build of the kernel crate and the host with `model/gen/ewd998_n3.rs`. Later deploys reuse
those layers until the Dockerfile steps or the copied sources change. The cache Volume
`warpspec-remote-cache` is created on first use, and `prune_cache` runs daily to delete entries
built more than 14 days ago and then the oldest until the rest fit in 20 GiB (`CACHE_MAX_AGE_S`,
`CACHE_MAX_BYTES`). A built model is about 12 MB, so that holds roughly 1,700 builds.

### 3. The Worker

```bash
cd remote/worker
npm ci                       # npm 9 or 10; .npmrc sets legacy-peer-deps
npx wrangler secret put MODAL_ENDPOINT_URL   # https://<workspace>--warpspec-remote.modal.run
npx wrangler secret put MODAL_AUTH_TOKEN     # the $TOKEN from step 1
npx wrangler secret put API_KEYS             # optional: comma-separated keys; unset means per-IP limits
npx wrangler deploy
curl -s https://warpspec-remote-gateway.<subdomain>.workers.dev/v1/health
```

The limits are plain vars in `wrangler.jsonc`; change them there and redeploy.

| Var | Default | Meaning |
|---|---|---|
| `RATE_LIMIT_PER_MINUTE` | 10 | Checks per caller per sliding minute |
| `GLOBAL_RATE_LIMIT_PER_MINUTE` | 120 | Checks for the whole service per sliding minute |
| `MAX_IN_FLIGHT` | 2 | Checks one caller may have running |
| `DAILY_GPU_SECONDS_PER_KEY` | 1800 | Budget per API key per UTC day |
| `DAILY_GPU_SECONDS_PER_IP` | 300 | Budget per IP per UTC day when no keys are configured |
| `GLOBAL_DAILY_GPU_SECONDS` | 14400 | Budget for the whole service per UTC day |
| `RESERVE_GPU_SECONDS` | 135 | Reserved when a check is admitted; charged in full when the outcome is unknown. Keep it at least the largest possible charge: 60 s GPU + 15 s overhead + 0.25 × 210 s of builds ≈ 128 s |
| `GPU_OVERHEAD_SECONDS` | 15 | Added to `gpu_ms` for a GPU container's startup |
| `COMPILE_COST_WEIGHT` | 0.25 | GPU-seconds charged per second of build |
| `UPSTREAM_TIMEOUT_SECONDS` | 130 | How long the Worker waits for Modal |
| `CORS_ORIGIN` | `*` | `Access-Control-Allow-Origin` |

### 4. A check from a terminal

```bash
cargo install --path cli --features remote
export WARPSPEC_REMOTE_URL=https://warpspec-remote-gateway.<subdomain>.workers.dev
export WARPSPEC_API_KEY=...   # when API_KEYS is set
warpspec check --remote path/to/Spec.tla [Spec.cfg] [--gpu-tier l40s|h100] [--json]
```

`--remote-url URL` overrides `WARPSPEC_REMOTE_URL`; plain `http://` is accepted only for
loopback, so a key never crosses the network in the clear. `--skip-liveness`, `--int-bits`,
`--slots` and `--compact` pass through within the protocol's bounds (`PROTOCOL.md`), and flags
that only make sense locally (`--cpu`, `--gpu`, `--threads`, `--frontier`, `--lib`, `--trace-limit`,
`--cache-dir`, `--no-cache`, `--build-only`) are refused next to `--remote`.

The report and exit codes are a local check's: 0 when it passes, 12 for a violated invariant,
11 for a deadlock, 75 or 76 for an evaluation error in the search, 10 for a false `ASSUME`, and 1
when there is no verdict (an unsupported spec, a full table, a refusal by the gateway, or a
service that can't be reached; the JSON `error.kind` is then `generation`, `capacity`, `runner`
or `remote`). The service sends TLC's three totals only, so the JSON `stats` hold `distinct`,
`generated` and `depth`, and there is no counterexample trace. A config with a `PROPERTY` is
refused as `unsupported`, since the GPU checks safety only; pass `--skip-liveness` to check its
invariants anyway. The service sends back the generator's notes, so the report lists what it left
unchecked as a local check does: the `PROPERTY` entries `--skip-liveness` skipped (a `[]P`
property with `P` a state predicate is still checked as an invariant) in `notes`, and any `ASSUME`
it could not evaluate in `unchecked_assumptions`.

### Operating it

- Logs: `modal app logs warpspec-remote`, and `npx wrangler tail` for the Worker.
- Rotate the backend token: create a new value, `modal secret create --force warpspec-remote-auth ...`,
  `npx wrangler secret put MODAL_AUTH_TOKEN`, then redeploy the Modal app so containers pick it up.
- Revoke a client key: remove it from `API_KEYS` with `wrangler secret put`.
- Empty the build cache: `modal volume rm -r warpspec-remote-cache /v1`. A deploy from a new commit
  makes new keys anyway, and `prune_cache` deletes the old ones within 14 days.
- A failed cache write is logged (`cache store failed`) and the check runs anyway.
- Stop everything: `modal app stop warpspec-remote` (the Worker then answers `502`).

## Cost

Modal bills containers by the second while they run, and nothing while they are idle. The figures
below use Modal's published list prices when this was written; check modal.com/pricing before
relying on them.

| Resource | Price | Per second |
|---|---|---|
| L40S | $1.95 / h | $0.000542 |
| H100 | $3.95 / h | $0.001097 |
| `build_model`: 8 CPU cores + 16 GiB | 8 × $0.0000131 + 16 × $0.00000222 per s | $0.000140 |

Each GPU and build container serves one input and is then discarded (`single_use_containers`,
see SECURITY.md), so every GPU run pays a cold start; the Worker's 15 s overhead allows for it.

| Check | Build | GPU billed | Cost on an L40S | On an H100 |
|---|---|---|---|---|
| Warm: cached build, 2 s search | none | about 15 s | $0.008 | $0.016 |
| Cold: small spec, about 30 s build | 30 s × $0.000140 = $0.004 | about 15 s | $0.012 | $0.021 |
| Worst case: every timeout reached | 210 s × $0.000140 = $0.029 | 60 s + 15 s | $0.070 | $0.112 |

The Volume cache adds storage at Modal's Volume rate, up to the 20 GiB `prune_cache` allows; that
rate wasn't checked for this estimate, so look it up on modal.com/pricing.

The build time comes from building `specs/regress/SelArm.cfg` (`compile_ms` 27,939: generator, PTX and host)
on a 24-core machine with the real toolchains; Modal's 8 cores will be slower
for larger models, which the 90 s build limits then cut off. The GPU cold start is an estimate,
not a measurement.

With the default budgets, the most one API key can spend in a day is 1,800 GPU-seconds, about
$0.98 on an L40S or $1.97 on an H100, and the most the whole service can spend is 14,400
GPU-seconds, about $7.80 or $15.80. Modal's `max_containers` caps concurrency as well: 8 builds,
4 L40S and 2 H100 containers at once.

## Development

```bash
# Rust client, and the CLI against a mock gateway
cargo clippy -p warpspec-remote-client --all-targets && cargo test -p warpspec-remote-client
cargo clippy -p warpspec --features remote --all-targets && cargo test -p warpspec --features remote --test remote

# Modal backend, without Modal or a GPU
cd remote/modal && uv sync && uv run ruff check . && uv run pytest

# Worker
cd remote/worker && npm ci && npx tsc --noEmit && npx vitest run && npx wrangler deploy --dry-run --outdir .wrangler/dry-run
```

The Modal tests cover request parsing, cache keys, command assembly, the bounded subprocess runner
(timeouts kill the process group, the environment is an allow-list, memory limits hold), output
parsing, the build sequence against a scripted toolchain, the cache, and the web app. The Worker
tests run the gateway against in-memory Durable Objects and a scripted upstream. `npx wrangler dev`
runs the Worker with its real Durable Object locally; put the three secrets in `worker/.dev.vars`
(gitignored).

import { describe, expect, it } from "vitest"
import { sha256Hex } from "../src/config"
import { GLOBAL_LIMITER, handle } from "../src/gateway"
import { MAX_BODY_BYTES } from "../src/protocol"
import { BASE_ENV, MODAL_TOKEN, OK_RESPONSE, SPEC_BODY, type UpstreamReply, harness } from "./helpers"

const URL_BASE = "https://gw.example.dev"

const post = (body: unknown, headers: Record<string, string> = {}) =>
  new Request(`${URL_BASE}/v1/check`, {
    method: "POST",
    headers: { "content-type": "application/json", "cf-connecting-ip": "203.0.113.7", ...headers },
    body: typeof body === "string" ? body : JSON.stringify(body),
  })

const get = (path: string, headers: Record<string, string> = {}) =>
  new Request(`${URL_BASE}${path}`, { headers: { "cf-connecting-ip": "203.0.113.7", ...headers } })

const errorOf = async (res: Response) => ((await res.json()) as { error: { code: string; message: string } }).error

const callerName = async (ip = "203.0.113.7") => `ip:${(await sha256Hex(`ip:${ip}`)).slice(0, 32)}`

const usage = async (h: ReturnType<typeof harness>, name: string) => h.limiters.get(name)?.usage(h.now())

describe("routing", () => {
  it("answers health without config, key or upstream", async () => {
    const h = harness({})
    const res = await handle(get("/v1/health"), h.deps)
    expect(res.status).toBe(200)
    expect(await res.json()).toEqual({ status: "ok", protocol: 1, component: "gateway" })
    expect(res.headers.get("access-control-allow-origin")).toBe("*")
    expect(h.calls).toEqual([])
  })

  it("answers CORS preflights", async () => {
    const h = harness({ ...BASE_ENV, CORS_ORIGIN: "https://app.example.dev" })
    const res = await handle(new Request(`${URL_BASE}/v1/check`, { method: "OPTIONS" }), h.deps)
    expect(res.status).toBe(204)
    expect(res.headers.get("access-control-allow-origin")).toBe("https://app.example.dev")
    expect(res.headers.get("access-control-allow-headers")).toContain("authorization")
    expect(res.headers.get("access-control-expose-headers")).toContain("retry-after")
  })

  it("refuses unknown routes and wrong methods in the protocol's shape", async () => {
    const h = harness()
    const missing = await handle(get("/v2/check"), h.deps)
    expect([missing.status, (await errorOf(missing)).code]).toEqual([404, "not_found"])
    const wrong = await handle(get("/v1/check"), h.deps)
    expect([wrong.status, (await errorOf(wrong)).code, wrong.headers.get("allow")]).toEqual([405, "method_not_allowed", "POST"])
  })

  it("fails closed without its secrets and never echoes them", async () => {
    const h = harness({ MODAL_ENDPOINT_URL: "http://plain.example.dev", MODAL_AUTH_TOKEN: "short" })
    const res = await handle(post(SPEC_BODY), h.deps)
    const err = await errorOf(res)
    expect([res.status, err.code]).toEqual([500, "misconfigured"])
    expect(err.message).toContain("MODAL_ENDPOINT_URL")
    expect(err.message).toContain("MODAL_AUTH_TOKEN")
    expect(err.message).not.toContain("short")
    expect(h.calls).toEqual([])
  })
})

describe("POST /v1/check", () => {
  it("forwards the parsed request with the backend token and settles to the GPU time used", async () => {
    const h = harness(BASE_ENV, [{ status: 200, body: { ...OK_RESPONSE, extra_backend_field: 1 } }])
    const res = await handle(post(SPEC_BODY, { authorization: "Bearer client-key-ignored-without-API_KEYS" }), h.deps)
    expect(res.status).toBe(200)
    expect(res.headers.get("x-warpspec-job")).toBe("fc-01ABC")
    expect(await res.json()).toEqual(OK_RESPONSE)

    expect(h.calls).toHaveLength(1)
    const call = h.calls[0]!
    expect([call.url, call.method, call.auth]).toEqual(["https://ws--warpspec-remote.modal.run/v1/check", "POST", `Bearer ${MODAL_TOKEN}`])
    // the validated bytes go on unchanged, defaults left to the backend
    expect(call.body).toBe(JSON.stringify(SPEC_BODY))
    // 1830 ms on the GPU plus the 15 s container overhead, in both limiters
    expect(await usage(h, await callerName())).toEqual({ usedMs: 16_830, inFlight: 0 })
    expect(await usage(h, GLOBAL_LIMITER)).toEqual({ usedMs: 16_830, inFlight: 0 })
  })

  it.each([
    ["not JSON", "{oops", "not JSON"],
    ["a traversal file name", { ...SPEC_BODY, files: { "../etc.tla": "", "Spec.cfg": "" } }, "files"],
    ["an unknown field", { ...SPEC_BODY, shell: "rm -rf /" }, "shell"],
    ["an out-of-range option", { ...SPEC_BODY, options: { slots: 1 } }, "slots"],
  ])("refuses %s with a 400 and never calls the backend", async (_, body, needle) => {
    const h = harness()
    const res = await handle(post(body), h.deps)
    const err = await errorOf(res)
    expect([res.status, err.code]).toEqual([400, "bad_request"])
    expect(err.message).toContain(needle)
    expect(h.calls).toEqual([])
    expect(h.limiters.size).toBe(0)
  })

  it("forwards a body exactly at the limit without growing it", async () => {
    const h = harness(BASE_ENV, [{ status: 200, body: OK_RESPONSE }])
    const shell = JSON.stringify({ ...SPEC_BODY, files: { ...SPEC_BODY.files, "Pad.tla": "" } })
    const pad = "x".repeat(MAX_BODY_BYTES - new TextEncoder().encode(shell).length)
    const body = JSON.stringify({ ...SPEC_BODY, files: { ...SPEC_BODY.files, "Pad.tla": pad } })
    expect(new TextEncoder().encode(body).length).toBe(MAX_BODY_BYTES)
    expect((await handle(post(body), h.deps)).status).toBe(200)
    expect(new TextEncoder().encode(h.calls[0]!.body!).length).toBe(MAX_BODY_BYTES)
  })

  it("refuses bodies over 512 KiB, declared or streamed", async () => {
    const h = harness()
    const big = { ...SPEC_BODY, files: { ...SPEC_BODY.files, "Big.tla": "x".repeat(600 * 1024) } }
    const declared = await handle(post(SPEC_BODY, { "content-length": String(600 * 1024) }), h.deps)
    expect([declared.status, (await errorOf(declared)).code]).toEqual([413, "payload_too_large"])
    const streamed = await handle(post(big), h.deps)
    expect(streamed.status).toBe(413)
    expect(h.calls).toEqual([])
  })

  it("requires a configured API key and keys limits by it", async () => {
    const env = { ...BASE_ENV, API_KEYS: "key-alpha, key-beta" }
    const h = harness(env, [{ status: 200, body: OK_RESPONSE }])
    for (const auth of [undefined, "Bearer wrong", "key-alpha", "Basic a2V5"]) {
      const res = await handle(post(SPEC_BODY, auth === undefined ? {} : { authorization: auth }), h.deps)
      expect([res.status, (await errorOf(res)).code]).toEqual([401, "unauthorized"])
    }
    expect(h.calls).toEqual([])
    const ok = await handle(post(SPEC_BODY, { authorization: "Bearer key-beta" }), h.deps)
    expect(ok.status).toBe(200)
    expect([...h.limiters.keys()]).toEqual([`key:${(await sha256Hex("key-beta")).slice(0, 32)}`, GLOBAL_LIMITER])
  })

  it("rate limits each caller over a sliding minute", async () => {
    const replies: UpstreamReply[] = [...Array(3)].map(() => ({ status: 200, body: OK_RESPONSE }))
    const h = harness({ ...BASE_ENV, RATE_LIMIT_PER_MINUTE: "2" }, replies)
    expect((await handle(post(SPEC_BODY), h.deps)).status).toBe(200)
    h.advance(20_000)
    expect((await handle(post(SPEC_BODY), h.deps)).status).toBe(200)
    h.advance(10_000)
    const limited = await handle(post(SPEC_BODY), h.deps)
    expect([limited.status, (await errorOf(limited)).code, limited.headers.get("retry-after")]).toEqual([429, "rate_limited", "30"])
    // another IP has its own window
    expect((await handle(post(SPEC_BODY, { "cf-connecting-ip": "198.51.100.1" }), h.deps)).status).toBe(200)
    expect(h.calls).toHaveLength(3)
  })

  it("stops a caller whose daily GPU budget is spent", async () => {
    // a 300 s budget admits two 120 s reservations, and each check is charged 60 s + 15 s
    const spend = { ...OK_RESPONSE, gpu_ms: 60_000 }
    const h = harness(BASE_ENV, [...Array(4)].map(() => ({ status: 200, body: spend })))
    for (let i = 0; i < 3; i++) expect((await handle(post(SPEC_BODY), h.deps)).status).toBe(200)
    const res = await handle(post(SPEC_BODY), h.deps)
    expect([res.status, (await errorOf(res)).code]).toEqual([429, "budget_exhausted"])
    expect(Number(res.headers.get("retry-after"))).toBe(12 * 3600)
    expect(h.calls).toHaveLength(3)
  })

  it("stops everyone once the global budget is spent and gives the caller's reservation back", async () => {
    const h = harness({ ...BASE_ENV, GLOBAL_DAILY_GPU_SECONDS: "100" })
    const res = await handle(post(SPEC_BODY), h.deps)
    expect([res.status, (await errorOf(res)).code]).toEqual([429, "global_budget_exhausted"])
    expect(await usage(h, await callerName())).toEqual({ usedMs: 0, inFlight: 0 })
    expect(h.calls).toEqual([])
  })

  it("answers 504 when the backend hangs and charges the full reservation", async () => {
    const h = harness({ ...BASE_ENV, UPSTREAM_TIMEOUT_SECONDS: "0.05" }, ["hang"])
    const res = await handle(post(SPEC_BODY), h.deps)
    expect([res.status, (await errorOf(res)).code]).toEqual([504, "upstream_timeout"])
    expect(await usage(h, await callerName())).toEqual({ usedMs: 135_000, inFlight: 0 })
  })

  it("passes a backend 504 through and charges the full reservation", async () => {
    const h = harness(BASE_ENV, [{ status: 504, body: { error: { code: "upstream_timeout", message: "the check ran past the backend's time limit" } } }])
    const res = await handle(post(SPEC_BODY), h.deps)
    expect([res.status, await errorOf(res)]).toEqual([504, { code: "upstream_timeout", message: "the check ran past the backend's time limit" }])
    expect(await usage(h, await callerName())).toEqual({ usedMs: 135_000, inFlight: 0 })
    expect(await usage(h, GLOBAL_LIMITER)).toEqual({ usedMs: 135_000, inFlight: 0 })
  })

  it.each<[string, UpstreamReply]>([
    ["an unreachable backend", "network-error"],
    ["a backend 500", { status: 500, body: { error: { code: "internal", message: "the backend failed" } } }],
    ["an answer outside the protocol", { status: 200, body: { ...OK_RESPONSE, distinct: null } }],
    ["HTML", { status: 200, body: "<html>oops</html>" }],
    ["a redirect", { status: 303, body: "" }],
  ])("answers 502 for %s", async (_, reply) => {
    const h = harness(BASE_ENV, [reply])
    const res = await handle(post(SPEC_BODY), h.deps)
    expect([res.status, (await errorOf(res)).code]).toEqual([502, "upstream_error"])
    expect((await usage(h, GLOBAL_LIMITER))?.inFlight).toBe(0)
  })

  it("charges a build that never reaches a GPU at the compile weight", async () => {
    const refused = { ...OK_RESPONSE, status: "unsupported", distinct: null, generated: null, depth: null, gpu_ms: 0, gpu_model: null, compile_ms: 80_000, cached: false, error: "the PTX build ran past 90 s" }
    const h = harness(BASE_ENV, [{ status: 200, body: refused }])
    const res = await handle(post(SPEC_BODY), h.deps)
    expect([res.status, ((await res.json()) as { status: string }).status]).toEqual([200, "unsupported"])
    expect(await usage(h, await callerName())).toEqual({ usedMs: 20_000, inFlight: 0 })
  })

  it("passes a backend 400 through and charges nothing", async () => {
    const h = harness(BASE_ENV, [{ status: 400, body: { error: { code: "bad_request", message: "files: too many" } } }])
    const res = await handle(post(SPEC_BODY), h.deps)
    expect([res.status, (await errorOf(res)).message]).toEqual([400, "files: too many"])
    expect(await usage(h, GLOBAL_LIMITER)).toEqual({ usedMs: 0, inFlight: 0 })
  })
})

describe("GET /v1/jobs/{id}", () => {
  const accepted = { job_id: "fc-slow1", state: "pending", poll_after_ms: 2000 }
  const finished = { ...OK_RESPONSE, job_id: "fc-slow1", status: "invariant", distinct: null, generated: null, depth: null, invariant_name: "TypeOK", gpu_ms: 50_000 }

  it("lets the submitter poll a slow check, charges it once, then serves it from the Durable Object", async () => {
    const h = harness(BASE_ENV, [
      { status: 202, body: accepted },
      { status: 202, body: accepted },
      { status: 200, body: finished },
    ])
    const first = await handle(post(SPEC_BODY), h.deps)
    expect([first.status, await first.json()]).toEqual([202, accepted])
    expect(await usage(h, await callerName())).toEqual({ usedMs: 135_000, inFlight: 1 })

    expect((await handle(get("/v1/jobs/fc-slow1"), h.deps)).status).toBe(202)
    // a poll within a second of the last never reaches the backend
    h.advance(300)
    const early = await handle(get("/v1/jobs/fc-slow1"), h.deps)
    expect([early.status, (await errorOf(early)).code, early.headers.get("retry-after")]).toEqual([429, "rate_limited", "1"])
    h.advance(700)
    const done = await handle(get("/v1/jobs/fc-slow1"), h.deps)
    expect([done.status, await done.json()]).toEqual([200, finished])
    expect(await usage(h, await callerName())).toEqual({ usedMs: 65_000, inFlight: 0 })
    expect(await usage(h, GLOBAL_LIMITER)).toEqual({ usedMs: 65_000, inFlight: 0 })

    const again = await handle(get("/v1/jobs/fc-slow1"), h.deps)
    expect([again.status, await again.json()]).toEqual([200, finished])
    expect(h.calls.map((c) => `${c.method} ${new URL(c.url).pathname}`)).toEqual(["POST /v1/check", "GET /v1/jobs/fc-slow1", "GET /v1/jobs/fc-slow1"])
    expect(await usage(h, GLOBAL_LIMITER)).toEqual({ usedMs: 65_000, inFlight: 0 })
  })

  it.each<[string, UpstreamReply, number, string]>([
    ["the backend lost it", { status: 404, body: { error: { code: "not_found", message: "no such job" } } }, 404, "not_found"],
    ["it ran past the backend's limit", { status: 504, body: { error: { code: "upstream_timeout", message: "the check ran past the backend's time limit" } } }, 504, "upstream_timeout"],
    ["it crashed", { status: 500, body: { error: { code: "job_failed", message: "the check failed on the backend" } } }, 502, "upstream_error"],
  ])("ends a job when %s, charges its reservation, and stops asking the backend", async (_, reply, status, code) => {
    const h = harness(BASE_ENV, [{ status: 202, body: accepted }, reply])
    await handle(post(SPEC_BODY), h.deps)
    const res = await handle(get("/v1/jobs/fc-slow1"), h.deps)
    expect([res.status, (await errorOf(res)).code]).toEqual([status, code])
    expect(await usage(h, await callerName())).toEqual({ usedMs: 135_000, inFlight: 0 })
    expect(await usage(h, GLOBAL_LIMITER)).toEqual({ usedMs: 135_000, inFlight: 0 })
    h.advance(5_000)
    expect((await handle(get("/v1/jobs/fc-slow1"), h.deps)).status).toBe(404)
    expect(h.calls).toHaveLength(2)
  })

  it("keeps a job open when the backend fails to answer a poll", async () => {
    const h = harness(BASE_ENV, [
      { status: 202, body: accepted },
      { status: 500, body: { error: { code: "internal", message: "the backend failed" } } },
      { status: 200, body: finished },
    ])
    await handle(post(SPEC_BODY), h.deps)
    const failed = await handle(get("/v1/jobs/fc-slow1"), h.deps)
    expect([failed.status, (await errorOf(failed)).code]).toEqual([502, "upstream_error"])
    expect(await usage(h, await callerName())).toEqual({ usedMs: 135_000, inFlight: 1 })
    h.advance(1_000)
    expect((await handle(get("/v1/jobs/fc-slow1"), h.deps)).status).toBe(200)
    expect(await usage(h, await callerName())).toEqual({ usedMs: 65_000, inFlight: 0 })
  })

  it("hides a job from every other caller", async () => {
    const h = harness(BASE_ENV, [{ status: 202, body: accepted }])
    await handle(post(SPEC_BODY), h.deps)
    const other = await handle(get("/v1/jobs/fc-slow1", { "cf-connecting-ip": "198.51.100.9" }), h.deps)
    expect([other.status, (await errorOf(other)).code]).toEqual([404, "not_found"])
    const bad = await handle(get("/v1/jobs/..%2Fadmin"), h.deps)
    expect(bad.status).toBe(404)
    expect(h.calls).toHaveLength(1)
  })
})

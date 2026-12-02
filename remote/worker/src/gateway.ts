/**
 * The gateway: routes, authenticates, limits and forwards to the Modal backend
 *
 * Every failure is a tagged error mapped to an HTTP response in one place (`errors.ts`). Once a
 * check is admitted it holds a GPU reservation in the caller's limiter and in the global one, and
 * every path from there settles both: to the GPU time used (plus weighted build time) when the backend answers, to nothing
 * when the backend refuses the request, and to the full reservation when the outcome is unknown
 * (a timeout, a lost or crashed job, or a malformed answer), since the GPU may have run
 */
import { Duration, Effect, Schema } from "effect"
import { type Config, parseConfig, sha256Hex } from "./config"
import {
  BadRequest,
  BudgetExhausted,
  type GatewayError,
  GlobalBudgetExhausted,
  MethodNotAllowed,
  NotFound,
  PayloadTooLarge,
  RateLimited,
  TooManyInFlight,
  Unauthorized,
  UpstreamError,
  UpstreamTimeout,
  describe,
} from "./errors"
import type { Admission, JobPoll, Limits } from "./limiter"
import { CheckRequest, CheckResponse, ErrorBody, JobAccepted, JobId, MAX_BODY_BYTES, PROTOCOL_VERSION, describeParseError } from "./protocol"

/** One limiter, as the Durable Object exposes it over RPC */
export interface Limiter {
  admit(reservationId: string, reserveMs: number, limits: Limits, now: number): Promise<Admission>
  settle(reservationId: string, chargedMs: number, now: number): Promise<void>
  recordJob(jobId: string, reservationId: string, now: number): Promise<void>
  pollJob(jobId: string, now: number): Promise<JobPoll>
  finishJob(jobId: string, result: CheckResponse, chargedMs: number, now: number): Promise<void>
  abandonJob(jobId: string, chargedMs: number, now: number): Promise<void>
}

/** Everything the gateway reaches outside itself, so tests can stand in for each */
export interface Deps {
  readonly env: Record<string, unknown>
  readonly limiter: (name: string) => Limiter
  readonly fetch: (url: string, init: RequestInit) => Promise<Response>
  readonly now: () => number
  readonly newId: () => string
}

export const GLOBAL_LIMITER = "global"
const MAX_UPSTREAM_BYTES = 1 << 20

interface Caller {
  readonly name: string
  readonly dailyBudgetMs: number
}

interface Upstream {
  readonly status: number
  readonly text: string
}

const json = (status: number, body: unknown, headers: Record<string, string> = {}): Response =>
  new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json; charset=utf-8", "cache-control": "no-store", ...headers },
  })

const withCors = (res: Response, origin: string): Response => {
  const h = new Headers(res.headers)
  h.set("access-control-allow-origin", origin)
  h.set("access-control-allow-methods", "GET, POST, OPTIONS")
  h.set("access-control-allow-headers", "authorization, content-type")
  h.set("access-control-expose-headers", "retry-after, x-warpspec-job")
  h.set("access-control-max-age", "86400")
  if (origin !== "*") h.append("vary", "origin")
  return new Response(res.body, { status: res.status, headers: h })
}

const promise = <A>(f: () => Promise<A>) => Effect.promise(f)

/** The caller's limiter name and budget: its API key's hash when keys are configured, else its IP's */
const identify = (request: Request, config: Config): Effect.Effect<Caller, Unauthorized> =>
  Effect.gen(function* () {
    if (config.apiKeyHashes.size > 0) {
      const m = /^Bearer ([\x21-\x7e]{1,512})$/.exec(request.headers.get("authorization") ?? "")
      if (m?.[1] === undefined) return yield* new Unauthorized({ message: "send an API key as Authorization: Bearer <key>" })
      const hash = yield* promise(() => sha256Hex(m[1] as string))
      if (!config.apiKeyHashes.has(hash)) return yield* new Unauthorized({ message: "unknown API key" })
      return { name: `key:${hash.slice(0, 32)}`, dailyBudgetMs: config.dailyGpuMsPerKey }
    }
    const ip = request.headers.get("cf-connecting-ip") ?? "unknown"
    const hash = yield* promise(() => sha256Hex(`ip:${ip}`))
    return { name: `ip:${hash.slice(0, 32)}`, dailyBudgetMs: config.dailyGpuMsPerIp }
  })

/** The body as text, refusing more than MAX_BODY_BYTES without reading past it */
const readBody = (request: Request): Effect.Effect<string, PayloadTooLarge | BadRequest> =>
  Effect.gen(function* () {
    const declared = request.headers.get("content-length")
    if (declared !== null && (!/^\d+$/.test(declared) || Number(declared) > MAX_BODY_BYTES)) {
      return yield* new PayloadTooLarge({ limit: MAX_BODY_BYTES })
    }
    if (request.body === null) return ""
    const reader = request.body.getReader()
    const chunks: Uint8Array[] = []
    let total = 0
    while (true) {
      const { done, value } = yield* Effect.tryPromise({
        try: () => reader.read(),
        catch: () => new BadRequest({ message: "the body could not be read" }),
      })
      if (done) break
      total += value.byteLength
      if (total > MAX_BODY_BYTES) {
        yield* promise(() => reader.cancel())
        return yield* new PayloadTooLarge({ limit: MAX_BODY_BYTES })
      }
      chunks.push(value)
    }
    const bytes = new Uint8Array(total)
    let at = 0
    for (const c of chunks) {
      bytes.set(c, at)
      at += c.byteLength
    }
    return yield* Effect.try({
      try: () => new TextDecoder("utf-8", { fatal: true, ignoreBOM: false }).decode(bytes),
      catch: () => new BadRequest({ message: "the body is not UTF-8" }),
    })
  })

const parseRequest = (text: string): Effect.Effect<CheckRequest, BadRequest> =>
  Effect.try({ try: () => JSON.parse(text) as unknown, catch: () => new BadRequest({ message: "the body is not JSON" }) }).pipe(
    Effect.flatMap((raw) =>
      Schema.decodeUnknown(CheckRequest)(raw, { onExcessProperty: "error", errors: "all" }).pipe(
        Effect.mapError((e) => new BadRequest({ message: describeParseError(e) })),
      ),
    ),
  )

/** One call to the backend, its whole answer read within the timeout */
const callUpstream = (
  deps: Deps,
  config: Config,
  method: "GET" | "POST",
  path: string,
  body?: string,
): Effect.Effect<Upstream, UpstreamError | UpstreamTimeout> =>
  Effect.tryPromise({
    try: async (signal) => {
      const res = await deps.fetch(config.upstream + path, {
        method,
        signal,
        redirect: "manual",
        headers: { authorization: `Bearer ${config.upstreamToken}`, "content-type": "application/json" },
        ...(body === undefined ? {} : { body }),
      })
      const text = await res.text()
      if (text.length > MAX_UPSTREAM_BYTES) throw new Error("oversized upstream body")
      return { status: res.status, text }
    },
    catch: () => new UpstreamError({ message: "could not reach the backend" }),
  }).pipe(
    Effect.timeoutFail({
      duration: Duration.millis(config.upstreamTimeoutMs),
      onTimeout: () => new UpstreamTimeout({ message: `the backend did not answer within ${config.upstreamTimeoutMs / 1000} s` }),
    }),
  )

const decodeUpstream = <A, I>(schema: Schema.Schema<A, I>, text: string): Effect.Effect<A, UpstreamError> =>
  Effect.try({ try: () => JSON.parse(text) as unknown, catch: () => new UpstreamError({ message: "the backend answered outside the protocol" }) }).pipe(
    Effect.flatMap((raw) => Schema.decodeUnknown(schema)(raw)),
    Effect.mapError(() => new UpstreamError({ message: "the backend answered outside the protocol" })),
  )

const upstreamError = (text: string): { code: string; message: string } | undefined => {
  try {
    return Schema.decodeUnknownSync(ErrorBody)(JSON.parse(text)).error
  } catch {
    return undefined
  }
}

/** The backend's own error message, when it sent one in the protocol's shape */
const upstreamMessage = (text: string, fallback: string): string => upstreamError(text)?.message ?? fallback

/** The backend's code for a job that crashed and will never answer, unlike a backend that failed to */
const JOB_FAILED = "job_failed"

/**
 * What a finished check is charged, in GPU milliseconds: the GPU run plus a container's startup,
 * and the build weighted by what its CPU container costs next to a GPU, so specs that build but
 * never reach a GPU still spend budget
 */
const charge = (resp: CheckResponse, config: Config): number =>
  Math.round((resp.gpu_ms > 0 ? resp.gpu_ms + config.gpuOverheadMs : 0) + resp.compile_ms * config.compileCostWeight)

const admit = (deps: Deps, config: Config, caller: Caller, reservationId: string, now: number) =>
  Effect.gen(function* () {
    const mine = deps.limiter(caller.name)
    const callerLimits: Limits = { perMinute: config.ratePerMinute, maxInFlight: config.maxInFlight, dailyBudgetMs: caller.dailyBudgetMs }
    const a = yield* promise(() => mine.admit(reservationId, config.reserveGpuMs, callerLimits, now))
    switch (a._tag) {
      case "RateLimited":
        return yield* new RateLimited({ message: `at most ${config.ratePerMinute} checks a minute`, retryAfterS: a.retryAfterS })
      case "TooManyInFlight":
        return yield* new TooManyInFlight({ message: `at most ${config.maxInFlight} checks at once`, retryAfterS: a.retryAfterS })
      case "BudgetExhausted":
        return yield* new BudgetExhausted({ message: "today's GPU budget for this caller is spent", retryAfterS: a.retryAfterS })
      case "Admitted":
        break
    }
    const globalLimits: Limits = { perMinute: config.globalRatePerMinute, maxInFlight: Number.MAX_SAFE_INTEGER, dailyBudgetMs: config.globalDailyGpuMs }
    const g = yield* promise(() => deps.limiter(GLOBAL_LIMITER).admit(reservationId, config.reserveGpuMs, globalLimits, now))
    if (g._tag !== "Admitted") {
      yield* promise(() => mine.settle(reservationId, 0, now))
      const message = g._tag === "BudgetExhausted" ? "today's GPU budget for the service is spent" : "the service is busy"
      return yield* g._tag === "BudgetExhausted"
        ? new GlobalBudgetExhausted({ message, retryAfterS: g.retryAfterS })
        : new RateLimited({ message, retryAfterS: g.retryAfterS })
    }
  })

const check = (request: Request, deps: Deps, config: Config) =>
  Effect.gen(function* () {
    const caller = yield* identify(request, config)
    const text = yield* readBody(request)
    yield* parseRequest(text)
    const now = deps.now()
    const rid = deps.newId()
    yield* admit(deps, config, caller, rid, now)

    const mine = deps.limiter(caller.name)
    const settleBoth = (chargedMs: number) =>
      promise(() => Promise.all([mine.settle(rid, chargedMs, deps.now()), deps.limiter(GLOBAL_LIMITER).settle(rid, chargedMs, deps.now())]))
    const unknownOutcome = () => settleBoth(config.reserveGpuMs)

    // the bytes that passed the strict decode go on unchanged: re-encoding would add the defaulted
    // options, and a body at the limit would then be over it at the backend
    const up = yield* callUpstream(deps, config, "POST", "/v1/check", text).pipe(Effect.tapError(unknownOutcome))
    switch (up.status) {
      case 200: {
        const resp = yield* decodeUpstream(CheckResponse, up.text).pipe(Effect.tapError(unknownOutcome))
        yield* settleBoth(charge(resp, config))
        return json(200, Schema.encodeSync(CheckResponse)(resp), { "x-warpspec-job": resp.job_id })
      }
      case 202: {
        const accepted = yield* decodeUpstream(JobAccepted, up.text).pipe(Effect.tapError(unknownOutcome))
        yield* promise(() => mine.recordJob(accepted.job_id, rid, deps.now()))
        return json(202, accepted, { "x-warpspec-job": accepted.job_id })
      }
      case 400:
        yield* settleBoth(0)
        return yield* new BadRequest({ message: upstreamMessage(up.text, "the backend refused the request") })
      case 413:
        yield* settleBoth(0)
        return yield* new PayloadTooLarge({ limit: MAX_BODY_BYTES })
      case 504:
        yield* unknownOutcome()
        return yield* new UpstreamTimeout({ message: upstreamMessage(up.text, "the check ran past the backend's time limit") })
      default:
        yield* unknownOutcome()
        return yield* new UpstreamError({ message: `the backend answered ${up.status}` })
    }
  })

const job = (request: Request, deps: Deps, config: Config, rawId: string) =>
  Effect.gen(function* () {
    const caller = yield* identify(request, config)
    const id = yield* Schema.decodeUnknown(JobId)(rawId).pipe(Effect.mapError(() => new NotFound({ message: "no such job" })))
    const mine = deps.limiter(caller.name)
    // only the caller that submitted a job finds it, so job ids can't be used to read others' results
    const poll = yield* promise(() => mine.pollJob(id, deps.now()))
    switch (poll._tag) {
      case "Unknown":
        return yield* new NotFound({ message: "no such job" })
      case "Done":
        return json(200, Schema.encodeSync(CheckResponse)(poll.result), { "x-warpspec-job": id })
      case "TooSoon":
        return yield* new RateLimited({ message: "poll a job at most once a second", retryAfterS: poll.retryAfterS })
      case "Running":
        break
    }
    // a job that will never finish is charged its whole reservation, since the GPU may have run
    const abandon = () =>
      promise(() =>
        Promise.all([
          mine.abandonJob(id, config.reserveGpuMs, deps.now()),
          deps.limiter(GLOBAL_LIMITER).settle(poll.reservationId, config.reserveGpuMs, deps.now()),
        ]),
      )

    const up = yield* callUpstream(deps, config, "GET", `/v1/jobs/${id}`)
    switch (up.status) {
      case 200: {
        const resp = yield* decodeUpstream(CheckResponse, up.text)
        const charged = charge(resp, config)
        yield* promise(() =>
          Promise.all([mine.finishJob(id, resp, charged, deps.now()), deps.limiter(GLOBAL_LIMITER).settle(poll.reservationId, charged, deps.now())]),
        )
        return json(200, Schema.encodeSync(CheckResponse)(resp), { "x-warpspec-job": id })
      }
      case 202:
        return json(202, yield* decodeUpstream(JobAccepted, up.text), { "x-warpspec-job": id })
      case 404:
        yield* abandon()
        return yield* new NotFound({ message: "the backend no longer has this job" })
      case 504:
        yield* abandon()
        return yield* new UpstreamTimeout({ message: upstreamMessage(up.text, "the check ran past the backend's time limit") })
      default:
        // any other failure may pass, so the job stays open to the next poll
        if (up.status === 500 && upstreamError(up.text)?.code === JOB_FAILED) {
          yield* abandon()
          return yield* new UpstreamError({ message: "the check failed on the backend" })
        }
        return yield* new UpstreamError({ message: `the backend answered ${up.status}` })
    }
  })

const route = (request: Request, deps: Deps): Effect.Effect<Response, GatewayError> =>
  Effect.gen(function* () {
    const { pathname } = new URL(request.url)
    if (pathname === "/v1/health") {
      if (request.method !== "GET") return yield* new MethodNotAllowed({ allow: "GET" })
      return json(200, { status: "ok", protocol: PROTOCOL_VERSION, component: "gateway" })
    }
    const config = yield* parseConfig(deps.env)
    if (pathname === "/v1/check") {
      if (request.method !== "POST") return yield* new MethodNotAllowed({ allow: "POST" })
      return yield* check(request, deps, config)
    }
    const m = /^\/v1\/jobs\/([^/]+)$/.exec(pathname)
    if (m?.[1] !== undefined) {
      if (request.method !== "GET") return yield* new MethodNotAllowed({ allow: "GET" })
      return yield* job(request, deps, config, m[1])
    }
    return yield* new NotFound({ message: "no such route" })
  })

const corsOrigin = (env: Record<string, unknown>): string => (typeof env.CORS_ORIGIN === "string" && env.CORS_ORIGIN !== "" ? env.CORS_ORIGIN : "*")

/** Answers one request; never rejects */
export const handle = (request: Request, deps: Deps): Promise<Response> => {
  const origin = corsOrigin(deps.env)
  if (request.method === "OPTIONS") return Promise.resolve(withCors(new Response(null, { status: 204 }), origin))
  return route(request, deps).pipe(
    Effect.catchAll((e) => {
      const d = describe(e)
      return Effect.succeed(json(d.status, { error: { code: d.code, message: d.message } }, d.headers))
    }),
    Effect.catchAllDefect((defect) => {
      console.error("gateway defect", defect)
      return Effect.succeed(json(500, { error: { code: "internal", message: "the gateway failed" } }))
    }),
    Effect.map((res) => withCors(res, origin)),
    Effect.runPromise,
  )
}

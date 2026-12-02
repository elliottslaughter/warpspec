/** The Worker's settings, parsed once from its env vars and secrets */
import { Effect, ParseResult, Schema } from "effect"
import { Misconfigured } from "./errors"

const Positive = Schema.NumberFromString.pipe(Schema.positive(), Schema.finite())
const withDefault = (d: number) => Schema.optionalWith(Positive, { default: () => d })

const HttpsUrl = Schema.String.pipe(
  Schema.filter((s) => {
    try {
      const u = new URL(s)
      return (u.protocol === "https:" && u.search === "" && u.hash === "") || "must be an https:// URL without query or fragment"
    } catch {
      return "must be a URL"
    }
  }),
)

const RawConfig = Schema.Struct({
  MODAL_ENDPOINT_URL: HttpsUrl,
  MODAL_AUTH_TOKEN: Schema.String.pipe(Schema.minLength(16)),
  API_KEYS: Schema.optional(Schema.String),
  RATE_LIMIT_PER_MINUTE: withDefault(10),
  GLOBAL_RATE_LIMIT_PER_MINUTE: withDefault(120),
  MAX_IN_FLIGHT: withDefault(2),
  DAILY_GPU_SECONDS_PER_KEY: withDefault(1800),
  DAILY_GPU_SECONDS_PER_IP: withDefault(300),
  GLOBAL_DAILY_GPU_SECONDS: withDefault(14400),
  RESERVE_GPU_SECONDS: withDefault(135),
  GPU_OVERHEAD_SECONDS: withDefault(15),
  COMPILE_COST_WEIGHT: Schema.optionalWith(Schema.NumberFromString.pipe(Schema.between(0, 10)), { default: () => 0.25 }),
  UPSTREAM_TIMEOUT_SECONDS: withDefault(130),
  CORS_ORIGIN: Schema.optionalWith(Schema.String, { default: () => "*" }),
})

export interface Config {
  readonly upstream: string
  readonly upstreamToken: string
  /** SHA-256 hex digests of the accepted API keys; empty means callers are limited per IP */
  readonly apiKeyHashes: ReadonlySet<string>
  readonly ratePerMinute: number
  readonly globalRatePerMinute: number
  readonly maxInFlight: number
  readonly dailyGpuMsPerKey: number
  readonly dailyGpuMsPerIp: number
  readonly globalDailyGpuMs: number
  readonly reserveGpuMs: number
  readonly gpuOverheadMs: number
  /** What one second of an 8-core build costs, in GPU seconds */
  readonly compileCostWeight: number
  readonly upstreamTimeoutMs: number
  readonly corsOrigin: string
}

export const sha256Hex = async (s: string): Promise<string> => {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(s))
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, "0")).join("")
}

/** The env, or Misconfigured naming every bad setting without echoing a secret's value */
export const parseConfig = (env: Record<string, unknown>): Effect.Effect<Config, Misconfigured> =>
  Effect.gen(function* () {
    const raw = yield* Schema.decodeUnknown(RawConfig)(env, { errors: "all" }).pipe(
      // only the setting names: an issue's message can quote the value, which may be a secret
      Effect.mapError((e) => {
        const names = new Set(ParseResult.ArrayFormatter.formatErrorSync(e).map((i) => String(i.path[0] ?? "env")))
        return new Misconfigured({ message: `invalid or missing settings: ${[...names].join(", ")}` })
      }),
    )
    const keys = (raw.API_KEYS ?? "")
      .split(",")
      .map((k) => k.trim())
      .filter((k) => k.length > 0)
    const apiKeyHashes = new Set(yield* Effect.promise(() => Promise.all(keys.map(sha256Hex))))
    return {
      upstream: raw.MODAL_ENDPOINT_URL.replace(/\/+$/, ""),
      upstreamToken: raw.MODAL_AUTH_TOKEN,
      apiKeyHashes,
      ratePerMinute: raw.RATE_LIMIT_PER_MINUTE,
      globalRatePerMinute: raw.GLOBAL_RATE_LIMIT_PER_MINUTE,
      maxInFlight: raw.MAX_IN_FLIGHT,
      dailyGpuMsPerKey: raw.DAILY_GPU_SECONDS_PER_KEY * 1000,
      dailyGpuMsPerIp: raw.DAILY_GPU_SECONDS_PER_IP * 1000,
      globalDailyGpuMs: raw.GLOBAL_DAILY_GPU_SECONDS * 1000,
      reserveGpuMs: raw.RESERVE_GPU_SECONDS * 1000,
      gpuOverheadMs: raw.GPU_OVERHEAD_SECONDS * 1000,
      compileCostWeight: raw.COMPILE_COST_WEIGHT,
      upstreamTimeoutMs: raw.UPSTREAM_TIMEOUT_SECONDS * 1000,
      corsOrigin: raw.CORS_ORIGIN,
    }
  })

import type { Deps } from "../src/gateway"
import { LimiterCore, type Storage } from "../src/limiter"

/** Durable Object storage in memory, cloning values as the real one does */
export class MemoryStorage implements Storage {
  readonly data = new Map<string, unknown>()
  async get<T>(key: string): Promise<T | undefined> {
    return structuredClone(this.data.get(key)) as T | undefined
  }
  async put<T>(key: string, value: T): Promise<void> {
    this.data.set(key, structuredClone(value))
  }
}

export interface UpstreamCall {
  readonly url: string
  readonly method: string
  readonly auth: string | null
  readonly body: string | undefined
}

export type UpstreamReply = { status: number; body: unknown } | "hang" | "network-error"

export const MODAL_TOKEN = "modal-token-0123456789"
export const BASE_ENV = { MODAL_ENDPOINT_URL: "https://ws--warpspec-remote.modal.run/", MODAL_AUTH_TOKEN: MODAL_TOKEN }

/** A gateway's dependencies with in-memory limiters, a settable clock and a scripted upstream */
export const harness = (env: Record<string, unknown> = BASE_ENV, replies: UpstreamReply[] = []) => {
  const limiters = new Map<string, LimiterCore>()
  const calls: UpstreamCall[] = []
  let now = Date.UTC(2026, 11, 1, 12, 0, 0)
  let ids = 0
  const deps: Deps = {
    env,
    limiter: (name) => {
      let l = limiters.get(name)
      if (l === undefined) {
        l = new LimiterCore(new MemoryStorage())
        limiters.set(name, l)
      }
      return l
    },
    fetch: (url, init) => {
      const headers = new Headers(init.headers)
      calls.push({ url, method: init.method ?? "GET", auth: headers.get("authorization"), body: init.body as string | undefined })
      const reply = replies.shift() ?? { status: 500, body: { error: { code: "internal", message: "no reply scripted" } } }
      if (reply === "network-error") return Promise.reject(new TypeError("fetch failed"))
      if (reply === "hang") {
        return new Promise((_, reject) => init.signal?.addEventListener("abort", () => reject(new Error("aborted"))))
      }
      const text = typeof reply.body === "string" ? reply.body : JSON.stringify(reply.body)
      return Promise.resolve(new Response(text, { status: reply.status, headers: { "content-type": "application/json" } }))
    },
    now: () => now,
    newId: () => `res-${++ids}`,
  }
  return {
    deps,
    calls,
    replies,
    limiters,
    advance: (ms: number) => {
      now += ms
    },
    now: () => now,
  }
}

export const SPEC_BODY = {
  root_module: "Spec",
  cfg_name: "Spec.cfg",
  files: { "Spec.tla": "---- MODULE Spec ----\n====\n", "Spec.cfg": "INIT Init\n" },
}

export const OK_RESPONSE = {
  status: "ok",
  job_id: "fc-01ABC",
  distinct: 1520618,
  generated: 11238019,
  depth: 59,
  elapsed_ms: 4210,
  compile_ms: 0,
  gpu_ms: 1830,
  cached: true,
  gpu_model: "NVIDIA L40S",
}

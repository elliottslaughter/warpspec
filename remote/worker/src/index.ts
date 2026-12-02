/** Worker entry: the gateway of `warpspec check --remote`, in front of the Modal backend */
import type { RateLimiterDO } from "./durable"
import { type Limiter, handle } from "./gateway"

export { RateLimiterDO } from "./durable"

export interface Env {
  readonly RATE_LIMITER: DurableObjectNamespace<RateLimiterDO>
  readonly [setting: string]: unknown
}

const limiterFor = (ns: Env["RATE_LIMITER"], name: string): Limiter => {
  const stub = ns.get(ns.idFromName(name))
  return {
    admit: (id, reserveMs, limits, now) => stub.admit(id, reserveMs, limits, now),
    settle: (id, chargedMs, now) => stub.settle(id, chargedMs, now),
    recordJob: (jobId, id, now) => stub.recordJob(jobId, id, now),
    pollJob: async (jobId, now) => (await stub.pollJob(jobId, now)) as Awaited<ReturnType<Limiter["pollJob"]>>,
    finishJob: (jobId, result, chargedMs, now) => stub.finishJob(jobId, result, chargedMs, now),
    abandonJob: (jobId, chargedMs, now) => stub.abandonJob(jobId, chargedMs, now),
  }
}

export default {
  fetch(request, env) {
    return handle(request, {
      env,
      limiter: (name) => limiterFor(env.RATE_LIMITER, name),
      fetch: (url, init) => fetch(url, init),
      now: () => Date.now(),
      newId: () => crypto.randomUUID(),
    })
  },
} satisfies ExportedHandler<Env>

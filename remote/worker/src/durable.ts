/**
 * The Durable Object behind every limiter: one instance per caller (named by its identity) and
 * one named "global". Its methods are called over RPC; the input gate serializes them, so each
 * one sees and writes a consistent state
 */
import { DurableObject } from "cloudflare:workers"
import { type Admission, type JobPoll, type Limits, LimiterCore } from "./limiter"
import type { CheckResponse } from "./protocol"

export class RateLimiterDO extends DurableObject {
  private readonly core = new LimiterCore(this.ctx.storage)

  admit(reservationId: string, reserveMs: number, limits: Limits, now: number): Promise<Admission> {
    return this.core.admit(reservationId, reserveMs, limits, now)
  }

  settle(reservationId: string, chargedMs: number, now: number): Promise<void> {
    return this.core.settle(reservationId, chargedMs, now)
  }

  recordJob(jobId: string, reservationId: string, now: number): Promise<void> {
    return this.core.recordJob(jobId, reservationId, now)
  }

  pollJob(jobId: string, now: number): Promise<JobPoll> {
    return this.core.pollJob(jobId, now)
  }

  abandonJob(jobId: string, chargedMs: number, now: number): Promise<void> {
    return this.core.abandonJob(jobId, chargedMs, now)
  }

  finishJob(jobId: string, result: CheckResponse, chargedMs: number, now: number): Promise<void> {
    return this.core.finishJob(jobId, result, chargedMs, now)
  }
}

/**
 * Per-caller and global admission: a sliding-window request limit, a cap on checks in flight,
 * and a daily GPU-second budget, with each check's worst case reserved up front and settled to
 * what it actually used. Also remembers which caller owns each async job
 *
 * One `LimiterCore` lives in each `RateLimiterDO` (one per caller, plus one named "global"),
 * whose input gate serializes the calls, so each method reads, changes and writes the whole state
 * without interleaving. Storage is anything with the Durable Object `get`/`put` shape
 */
import { Schema } from "effect"
import type { CheckResponse } from "./protocol"

export interface Storage {
  get<T>(key: string): Promise<T | undefined>
  put<T>(key: string, value: T): Promise<void>
}

export interface Limits {
  /** Requests admitted per sliding minute; undefined for no limit */
  readonly perMinute: number | undefined
  /** Checks holding a reservation at once */
  readonly maxInFlight: number
  /** GPU milliseconds per UTC day, reservations included */
  readonly dailyBudgetMs: number
}

export type Admission =
  | { readonly _tag: "Admitted" }
  | { readonly _tag: "RateLimited"; readonly retryAfterS: number }
  | { readonly _tag: "TooManyInFlight"; readonly retryAfterS: number }
  | { readonly _tag: "BudgetExhausted"; readonly retryAfterS: number }

/** What a poll of one of this caller's jobs finds */
export type JobPoll =
  | { readonly _tag: "Unknown" }
  | { readonly _tag: "Done"; readonly result: CheckResponse }
  | { readonly _tag: "TooSoon"; readonly retryAfterS: number }
  | { readonly _tag: "Running"; readonly reservationId: string }

export const WINDOW_MS = 60_000
/** A reservation nobody settles (a lost job, a Worker that died mid-request) is charged in full after this */
export const RESERVATION_TTL_MS = 30 * 60_000
export const JOB_TTL_MS = 24 * 60 * 60_000
/** Polls of a running job closer together than this are refused, so polling can't flood the backend */
export const MIN_POLL_INTERVAL_MS = 1_000
const STATE_KEY = "state"

const Reservation = Schema.Struct({ reservedMs: Schema.Number, createdAt: Schema.Number })
const StoredJob = Schema.Struct({
  reservationId: Schema.String,
  createdAt: Schema.Number,
  lastPollAt: Schema.optional(Schema.Number),
  result: Schema.optional(Schema.Unknown),
})
const State = Schema.Struct({
  window: Schema.Array(Schema.Number),
  day: Schema.String,
  usedMs: Schema.Number,
  reservations: Schema.Record({ key: Schema.String, value: Reservation }),
  jobs: Schema.Record({ key: Schema.String, value: StoredJob }),
})
type State = Schema.Schema.Type<typeof State>
type Mutable<T> = { -readonly [K in keyof T]: T[K] extends object ? Mutable<T[K]> : T[K] }

export const utcDay = (now: number): string => new Date(now).toISOString().slice(0, 10)
const secondsToMidnight = (now: number): number => {
  const d = new Date(now)
  return (Date.UTC(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate() + 1) - now) / 1000
}

export class LimiterCore {
  constructor(private readonly storage: Storage) {}

  /** The state rolled forward to `now`: old window entries dropped, expired reservations charged, a new day started */
  private async load(now: number): Promise<Mutable<State>> {
    const raw = await this.storage.get<unknown>(STATE_KEY)
    // a state that fails to decode is a bug; refusing everything beats forgetting what was spent
    const s: Mutable<State> =
      raw === undefined
        ? { window: [], day: utcDay(now), usedMs: 0, reservations: {}, jobs: {} }
        : (structuredClone(Schema.decodeUnknownSync(State)(raw)) as Mutable<State>)
    s.window = s.window.filter((t) => t > now - WINDOW_MS)
    for (const [id, r] of Object.entries(s.reservations)) {
      if (r.createdAt <= now - RESERVATION_TTL_MS) delete s.reservations[id]
    }
    for (const [id, j] of Object.entries(s.jobs)) {
      if (j.createdAt <= now - JOB_TTL_MS) delete s.jobs[id]
    }
    const today = utcDay(now)
    if (s.day !== today) {
      // open reservations carry into the new day, since they will be settled there
      s.day = today
      s.usedMs = Object.values(s.reservations).reduce((a, r) => a + r.reservedMs, 0)
    }
    return s
  }

  private save(s: State): Promise<void> {
    return this.storage.put(STATE_KEY, s)
  }

  /** Admits a check and reserves `reserveMs` of GPU time under `reservationId`, or says why not */
  async admit(reservationId: string, reserveMs: number, limits: Limits, now: number): Promise<Admission> {
    const s = await this.load(now)
    const oldest = s.window[0]
    if (limits.perMinute !== undefined && s.window.length >= limits.perMinute && oldest !== undefined) {
      return { _tag: "RateLimited", retryAfterS: (oldest + WINDOW_MS - now) / 1000 }
    }
    const open = Object.values(s.reservations)
    if (open.length >= limits.maxInFlight) {
      const first = Math.min(...open.map((r) => r.createdAt))
      return { _tag: "TooManyInFlight", retryAfterS: Math.min(30, (first + RESERVATION_TTL_MS - now) / 1000) }
    }
    if (s.usedMs + reserveMs > limits.dailyBudgetMs) {
      return { _tag: "BudgetExhausted", retryAfterS: secondsToMidnight(now) }
    }
    s.window.push(now)
    s.usedMs += reserveMs
    s.reservations[reservationId] = { reservedMs: reserveMs, createdAt: now }
    await this.save(s)
    return { _tag: "Admitted" }
  }

  /** Replaces a reservation with what the check used; settling twice or an unknown id does nothing */
  async settle(reservationId: string, chargedMs: number, now: number): Promise<void> {
    const s = await this.load(now)
    const r = s.reservations[reservationId]
    if (r === undefined) return
    delete s.reservations[reservationId]
    s.usedMs = Math.max(0, s.usedMs - r.reservedMs + chargedMs)
    await this.save(s)
  }

  /** Remembers that `jobId` belongs to this caller and still holds `reservationId` */
  async recordJob(jobId: string, reservationId: string, now: number): Promise<void> {
    const s = await this.load(now)
    s.jobs[jobId] ??= { reservationId, createdAt: now }
    await this.save(s)
  }

  /**
   * This caller's job by that id: its stored result, or leave to ask the backend about it, at most
   * once per MIN_POLL_INTERVAL_MS
   */
  async pollJob(jobId: string, now: number): Promise<JobPoll> {
    const s = await this.load(now)
    const j = s.jobs[jobId]
    if (j === undefined) return { _tag: "Unknown" }
    if (j.result !== undefined) return { _tag: "Done", result: j.result as CheckResponse }
    if (j.lastPollAt !== undefined && now - j.lastPollAt < MIN_POLL_INTERVAL_MS) {
      return { _tag: "TooSoon", retryAfterS: (j.lastPollAt + MIN_POLL_INTERVAL_MS - now) / 1000 }
    }
    j.lastPollAt = now
    await this.save(s)
    return { _tag: "Running", reservationId: j.reservationId }
  }

  /** Stores a job's result and settles its reservation; only the first call for a job charges */
  async finishJob(jobId: string, result: CheckResponse, chargedMs: number, now: number): Promise<void> {
    const s = await this.load(now)
    const j = s.jobs[jobId]
    if (j === undefined || j.result !== undefined) return
    j.result = result
    const r = s.reservations[j.reservationId]
    if (r !== undefined) {
      delete s.reservations[j.reservationId]
      s.usedMs = Math.max(0, s.usedMs - r.reservedMs + chargedMs)
    }
    await this.save(s)
  }

  /**
   * Forgets a job whose result will never come (the backend lost it or stopped it at its time
   * limit) and settles its reservation; later polls find no such job
   */
  async abandonJob(jobId: string, chargedMs: number, now: number): Promise<void> {
    const s = await this.load(now)
    const j = s.jobs[jobId]
    if (j === undefined || j.result !== undefined) return
    delete s.jobs[jobId]
    const r = s.reservations[j.reservationId]
    if (r !== undefined) {
      delete s.reservations[j.reservationId]
      s.usedMs = Math.max(0, s.usedMs - r.reservedMs + chargedMs)
    }
    await this.save(s)
  }

  /** Today's GPU milliseconds, reservations included, for tests and operators */
  async usage(now: number): Promise<{ usedMs: number; inFlight: number }> {
    const s = await this.load(now)
    return { usedMs: s.usedMs, inFlight: Object.keys(s.reservations).length }
  }
}

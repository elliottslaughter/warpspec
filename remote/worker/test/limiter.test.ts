import { describe, expect, it } from "vitest"
import { LimiterCore, MIN_POLL_INTERVAL_MS, RESERVATION_TTL_MS, type Limits } from "../src/limiter"
import { MemoryStorage } from "./helpers"

const T0 = Date.UTC(2026, 11, 1, 12, 0, 0)
const limits: Limits = { perMinute: 3, maxInFlight: 10, dailyBudgetMs: 100_000 }

describe("LimiterCore", () => {
  it("allows perMinute requests in any sliding minute", async () => {
    const l = new LimiterCore(new MemoryStorage())
    for (let i = 0; i < 3; i++) {
      expect(await l.admit(`r${i}`, 0, limits, T0 + i * 10_000)).toEqual({ _tag: "Admitted" })
    }
    expect(await l.admit("r3", 0, limits, T0 + 30_000)).toEqual({ _tag: "RateLimited", retryAfterS: 30 })
    // the first request leaves the window at T0 + 60 s
    expect((await l.admit("r4", 0, limits, T0 + 60_001))._tag).toBe("Admitted")
  })

  it("caps checks in flight until one settles", async () => {
    const l = new LimiterCore(new MemoryStorage())
    const two = { ...limits, perMinute: undefined, maxInFlight: 2 }
    await l.admit("a", 1000, two, T0)
    await l.admit("b", 1000, two, T0)
    expect((await l.admit("c", 1000, two, T0))._tag).toBe("TooManyInFlight")
    await l.settle("a", 500, T0)
    expect((await l.admit("c", 1000, two, T0))._tag).toBe("Admitted")
  })

  it("reserves the worst case and settles to what was used", async () => {
    const l = new LimiterCore(new MemoryStorage())
    await l.admit("a", 60_000, limits, T0)
    expect(await l.usage(T0)).toEqual({ usedMs: 60_000, inFlight: 1 })
    // a second 60 s reservation would pass the 100 s budget
    expect(await l.admit("b", 60_000, limits, T0)).toEqual({ _tag: "BudgetExhausted", retryAfterS: 12 * 3600 })
    await l.settle("a", 7_000, T0)
    await l.settle("a", 7_000, T0)
    expect(await l.usage(T0)).toEqual({ usedMs: 7_000, inFlight: 0 })
    expect((await l.admit("b", 60_000, limits, T0))._tag).toBe("Admitted")
  })

  it("starts a new budget each UTC day, carrying open reservations", async () => {
    const l = new LimiterCore(new MemoryStorage())
    const lateEvening = Date.UTC(2026, 11, 1, 23, 50, 0)
    await l.admit("a", 90_000, limits, lateEvening)
    await l.settle("a", 90_000, lateEvening)
    await l.admit("open", 5_000, limits, lateEvening)
    expect(await l.usage(lateEvening)).toEqual({ usedMs: 95_000, inFlight: 1 })
    const tomorrow = Date.UTC(2026, 11, 2, 0, 0, 1)
    expect(await l.usage(tomorrow)).toEqual({ usedMs: 5_000, inFlight: 1 })
  })

  it("charges an abandoned reservation in full once it expires", async () => {
    const l = new LimiterCore(new MemoryStorage())
    const one = { ...limits, maxInFlight: 1 }
    await l.admit("lost", 40_000, one, T0)
    const later = T0 + RESERVATION_TTL_MS + 1
    expect(await l.usage(later)).toEqual({ usedMs: 40_000, inFlight: 0 })
    expect((await l.admit("next", 40_000, one, later))._tag).toBe("Admitted")
    await l.settle("lost", 0, later)
    expect((await l.usage(later)).usedMs).toBe(80_000)
  })

  it("keeps a job's result and charges it once", async () => {
    const l = new LimiterCore(new MemoryStorage())
    await l.admit("r", 60_000, limits, T0)
    await l.recordJob("fc-1", "r", T0)
    expect(await l.pollJob("fc-1", T0)).toEqual({ _tag: "Running", reservationId: "r" })
    expect(await l.pollJob("fc-other", T0)).toEqual({ _tag: "Unknown" })
    const result = { status: "deadlock", job_id: "fc-1", gpu_ms: 1000 } as never
    await l.finishJob("fc-1", result, 2_000, T0)
    await l.finishJob("fc-1", result, 50_000, T0)
    // a finished job is served at any rate
    expect(await l.pollJob("fc-1", T0)).toEqual({ _tag: "Done", result })
    expect(await l.pollJob("fc-1", T0)).toEqual({ _tag: "Done", result })
    expect(await l.usage(T0)).toEqual({ usedMs: 2_000, inFlight: 0 })
  })

  it("throttles polls of a running job", async () => {
    const l = new LimiterCore(new MemoryStorage())
    await l.admit("r", 60_000, limits, T0)
    await l.recordJob("fc-1", "r", T0)
    expect((await l.pollJob("fc-1", T0))._tag).toBe("Running")
    expect(await l.pollJob("fc-1", T0 + 400)).toEqual({ _tag: "TooSoon", retryAfterS: 0.6 })
    // a refused poll doesn't push the next one back
    expect((await l.pollJob("fc-1", T0 + MIN_POLL_INTERVAL_MS))._tag).toBe("Running")
  })

  it("forgets an abandoned job and charges what it is told, once", async () => {
    const l = new LimiterCore(new MemoryStorage())
    await l.admit("r", 60_000, limits, T0)
    await l.recordJob("fc-1", "r", T0)
    await l.abandonJob("fc-1", 60_000, T0)
    await l.abandonJob("fc-1", 99_000, T0)
    expect(await l.pollJob("fc-1", T0 + 5_000)).toEqual({ _tag: "Unknown" })
    expect(await l.usage(T0)).toEqual({ usedMs: 60_000, inFlight: 0 })
  })

  it("refuses to run on a state it cannot read", async () => {
    const s = new MemoryStorage()
    s.data.set("state", { window: "not an array" })
    await expect(new LimiterCore(s).admit("a", 0, limits, T0)).rejects.toThrow()
  })
})

/**
 * The JSON wire protocol of remote/PROTOCOL.md, version 1, as Effect schemas
 *
 * Requests are decoded with excess properties refused and re-encoded before they are forwarded,
 * so the backend only ever receives what these schemas allow. Responses from the backend are
 * decoded too, so a broken or compromised backend can't hand clients something outside the protocol
 */
import { ParseResult, Schema } from "effect"

export const PROTOCOL_VERSION = 1
export const MAX_BODY_BYTES = 512 * 1024
export const MAX_FILES = 64
export const MAX_NOTES = 64
export const MAX_NOTE_CHARS = 1000

const hasLetter = (s: string) => /[A-Za-z]/.test(s)

/** 1 to 64 of [A-Za-z0-9_] with at least one letter */
export const ModuleName = Schema.String.pipe(
  Schema.pattern(/^[A-Za-z0-9_]{1,64}$/),
  Schema.filter(hasLetter, { message: () => "a module name needs a letter" }),
  Schema.brand("ModuleName"),
)

/** A module name plus .tla or .cfg, so never a path */
export const FileName = Schema.String.pipe(
  Schema.pattern(/^[A-Za-z0-9_]{1,64}\.(tla|cfg)$/),
  Schema.filter((s) => hasLetter(s.slice(0, s.lastIndexOf("."))), { message: () => "a file name needs a letter" }),
  Schema.brand("FileName"),
)

/** Safe in a URL path: 1 to 128 of [A-Za-z0-9_-] */
export const JobId = Schema.String.pipe(Schema.pattern(/^[A-Za-z0-9_-]{1,128}$/), Schema.brand("JobId"))
export type JobId = typeof JobId.Type

const bounded = (min: number, max: number) => Schema.NullOr(Schema.Int.pipe(Schema.between(min, max)))

export const GpuTier = Schema.Literal("l40s", "h100")

export const CheckOptions = Schema.Struct({
  skip_liveness: Schema.optionalWith(Schema.Boolean, { default: () => false }),
  compact_buckets: Schema.optionalWith(bounded(2 ** 10, 2 ** 28), { default: () => null }),
  slots: Schema.optionalWith(bounded(2 ** 10, 2 ** 31), { default: () => null }),
  int_bits: Schema.optionalWith(bounded(2, 16), { default: () => null }),
  gpu_tier: Schema.optionalWith(GpuTier, { default: () => "l40s" as const }),
})

export const CheckRequest = Schema.Struct({
  root_module: ModuleName,
  cfg_name: FileName,
  files: Schema.Record({ key: FileName, value: Schema.String }),
  options: Schema.optionalWith(CheckOptions, {
    default: () => ({ skip_liveness: false, compact_buckets: null, slots: null, int_bits: null, gpu_tier: "l40s" as const }),
  }),
}).pipe(
  Schema.filter((r) => {
    const n = Object.keys(r.files).length
    if (n < 1 || n > MAX_FILES) return `files must hold 1 to ${MAX_FILES} files, not ${n}`
    if (!r.cfg_name.endsWith(".cfg")) return "cfg_name must end in .cfg"
    for (const needed of [`${r.root_module}.tla`, r.cfg_name]) {
      if (!Object.hasOwn(r.files, needed)) return `files has no ${needed}`
    }
    return true
  }),
)
export type CheckRequest = typeof CheckRequest.Type

/** At most MAX_NOTE_CHARS characters, counted as code points as the backend and client count them */
const Note = Schema.String.pipe(
  Schema.filter((s) => [...s].length <= MAX_NOTE_CHARS, { message: () => `a note has at most ${MAX_NOTE_CHARS} characters` }),
)

const Count = Schema.NullOr(Schema.NonNegativeInt)
const Millis = Schema.NonNegativeInt

export const CheckResponse = Schema.Struct({
  status: Schema.Literal("ok", "invariant", "deadlock", "error", "unsupported"),
  job_id: JobId,
  distinct: Count,
  generated: Count,
  depth: Count,
  elapsed_ms: Millis,
  compile_ms: Millis,
  gpu_ms: Millis,
  cached: Schema.Boolean,
  gpu_model: Schema.NullOr(Schema.String),
  invariant_name: Schema.optional(Schema.String),
  error: Schema.optional(Schema.String),
  trace: Schema.optional(Schema.Array(Schema.String)),
  // the generator's notes, such as ASSUMEs it could not evaluate; absent when there are none
  notes: Schema.optional(Schema.Array(Note).pipe(Schema.maxItems(MAX_NOTES))),
}).pipe(
  Schema.filter((r) => {
    const counts = [r.distinct, r.generated, r.depth]
    const ok = r.status === "ok"
    if (ok ? counts.some((c) => c === null) : counts.some((c) => c !== null)) return "counts are set exactly when status is ok"
    if ((r.status === "invariant") !== (r.invariant_name !== undefined)) return "invariant_name is set exactly when status is invariant"
    if ((r.status === "error" || r.status === "unsupported") !== (r.error !== undefined)) return "error is set exactly when status is error or unsupported"
    return true
  }),
)
export type CheckResponse = typeof CheckResponse.Type

export const JobAccepted = Schema.Struct({
  job_id: JobId,
  state: Schema.Literal("pending"),
  poll_after_ms: Millis,
})
export type JobAccepted = typeof JobAccepted.Type

export const ErrorBody = Schema.Struct({
  error: Schema.Struct({ code: Schema.String, message: Schema.String }),
})

/** A one-line account of what failed to decode, for a 400's message */
export const describeParseError = (e: ParseResult.ParseError): string =>
  ParseResult.ArrayFormatter.formatErrorSync(e)
    .slice(0, 5)
    .map((i) => (i.path.length ? `${i.path.join(".")}: ${i.message}` : i.message))
    .join("; ")

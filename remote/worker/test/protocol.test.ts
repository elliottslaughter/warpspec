import { Either, Schema } from "effect"
import { describe, expect, it } from "vitest"
import { CheckRequest, CheckResponse } from "../src/protocol"
import { OK_RESPONSE, SPEC_BODY } from "./helpers"

const decodeRequest = (u: unknown) => Schema.decodeUnknownEither(CheckRequest)(u, { onExcessProperty: "error" })

describe("CheckRequest", () => {
  it("fills in the default options and encodes back to the full shape", () => {
    const r = decodeRequest(SPEC_BODY)
    expect(Either.isRight(r)).toBe(true)
    if (Either.isRight(r)) {
      expect(Schema.encodeSync(CheckRequest)(r.right)).toEqual({
        ...SPEC_BODY,
        options: { skip_liveness: false, compact_buckets: null, slots: null, int_bits: null, gpu_tier: "l40s" },
      })
    }
  })

  it.each([
    ["a traversal file name", { ...SPEC_BODY, files: { "../Spec.tla": "", "Spec.cfg": "" } }],
    ["a nested file name", { ...SPEC_BODY, files: { ...SPEC_BODY.files, "a/B.tla": "" } }],
    ["a dotfile", { ...SPEC_BODY, files: { ...SPEC_BODY.files, ".x.tla": "" } }],
    ["another extension", { ...SPEC_BODY, files: { ...SPEC_BODY.files, "x.rs": "" } }],
    ["a missing root module", { ...SPEC_BODY, files: { "Spec.cfg": "" } }],
    ["a cfg_name that is a module", { ...SPEC_BODY, cfg_name: "Spec.tla" }],
    ["a digits-only module", { ...SPEC_BODY, root_module: "123" }],
    ["an unknown field", { ...SPEC_BODY, extra: true }],
    ["an unknown option", { ...SPEC_BODY, options: { frontier: 1 } }],
    ["slots below the bound", { ...SPEC_BODY, options: { slots: 10 } }],
    ["a fractional int_bits", { ...SPEC_BODY, options: { int_bits: 5.5 } }],
    ["an unknown tier", { ...SPEC_BODY, options: { gpu_tier: "a100" } }],
    ["a string boolean", { ...SPEC_BODY, options: { skip_liveness: "true" } }],
    ["65 files", { ...SPEC_BODY, files: Object.fromEntries([...Array(65).keys()].map((i) => [`M${i}.tla`, ""]).concat([["Spec.tla", ""], ["Spec.cfg", ""]])) }],
  ])("refuses %s", (_, body) => {
    expect(Either.isLeft(decodeRequest(body))).toBe(true)
  })
})

describe("CheckResponse", () => {
  it("accepts a finished check and ignores fields from newer backends", () => {
    expect(Either.isRight(Schema.decodeUnknownEither(CheckResponse)({ ...OK_RESPONSE, future: 1 }))).toBe(true)
  })

  it("keeps the generator's notes through a decode and an encode", () => {
    const withNotes = { ...OK_RESPONSE, notes: ["ASSUME A not checked"] }
    const decoded = Schema.decodeUnknownSync(CheckResponse)(withNotes)
    expect(Schema.encodeSync(CheckResponse)(decoded)).toEqual(withNotes)
    expect(Schema.encodeSync(CheckResponse)(Schema.decodeUnknownSync(CheckResponse)(OK_RESPONSE))).not.toHaveProperty("notes")
    // characters are code points, as the backend counts them, not UTF-16 units
    const astral = { ...OK_RESPONSE, notes: ["\u{1F600}".repeat(1000)] }
    expect(Either.isRight(Schema.decodeUnknownEither(CheckResponse)(astral))).toBe(true)
  })

  it.each([
    ["ok without counts", { ...OK_RESPONSE, distinct: null }],
    ["invariant without a name", { ...OK_RESPONSE, status: "invariant", distinct: null, generated: null, depth: null }],
    ["error without a message", { ...OK_RESPONSE, status: "error", distinct: null, generated: null, depth: null }],
    ["a job id with a slash", { ...OK_RESPONSE, job_id: "../x" }],
    ["negative counts", { ...OK_RESPONSE, distinct: -1 }],
    ["a note that is not a string", { ...OK_RESPONSE, notes: [1] }],
    ["too many notes", { ...OK_RESPONSE, notes: Array.from({ length: 65 }, () => "n") }],
    ["an overlong note", { ...OK_RESPONSE, notes: ["n".repeat(1001)] }],
  ])("refuses %s", (_, body) => {
    expect(Either.isLeft(Schema.decodeUnknownEither(CheckResponse)(body))).toBe(true)
  })
})

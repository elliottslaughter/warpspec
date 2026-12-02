/** Every way the gateway can refuse a request, and the HTTP response each becomes */
import { Data } from "effect"

export class BadRequest extends Data.TaggedError("BadRequest")<{ readonly message: string }> {}
export class Unauthorized extends Data.TaggedError("Unauthorized")<{ readonly message: string }> {}
export class NotFound extends Data.TaggedError("NotFound")<{ readonly message: string }> {}
export class MethodNotAllowed extends Data.TaggedError("MethodNotAllowed")<{ readonly allow: string }> {}
export class PayloadTooLarge extends Data.TaggedError("PayloadTooLarge")<{ readonly limit: number }> {}
export class RateLimited extends Data.TaggedError("RateLimited")<{ readonly message: string; readonly retryAfterS: number }> {}
export class TooManyInFlight extends Data.TaggedError("TooManyInFlight")<{ readonly message: string; readonly retryAfterS: number }> {}
export class BudgetExhausted extends Data.TaggedError("BudgetExhausted")<{ readonly message: string; readonly retryAfterS: number }> {}
export class GlobalBudgetExhausted extends Data.TaggedError("GlobalBudgetExhausted")<{ readonly message: string; readonly retryAfterS: number }> {}
export class Misconfigured extends Data.TaggedError("Misconfigured")<{ readonly message: string }> {}
export class UpstreamError extends Data.TaggedError("UpstreamError")<{ readonly message: string }> {}
export class UpstreamTimeout extends Data.TaggedError("UpstreamTimeout")<{ readonly message: string }> {}

export type GatewayError =
  | BadRequest
  | Unauthorized
  | NotFound
  | MethodNotAllowed
  | PayloadTooLarge
  | RateLimited
  | TooManyInFlight
  | BudgetExhausted
  | GlobalBudgetExhausted
  | Misconfigured
  | UpstreamError
  | UpstreamTimeout

/** Status, protocol code, message and extra headers of an error response */
export interface ErrorResponse {
  readonly status: number
  readonly code: string
  readonly message: string
  readonly headers: Record<string, string>
}

const retry = (s: number) => ({ "retry-after": String(Math.max(1, Math.ceil(s))) })

export const describe = (e: GatewayError): ErrorResponse => {
  switch (e._tag) {
    case "BadRequest":
      return { status: 400, code: "bad_request", message: e.message, headers: {} }
    case "Unauthorized":
      return { status: 401, code: "unauthorized", message: e.message, headers: { "www-authenticate": "Bearer" } }
    case "NotFound":
      return { status: 404, code: "not_found", message: e.message, headers: {} }
    case "MethodNotAllowed":
      return { status: 405, code: "method_not_allowed", message: `use ${e.allow}`, headers: { allow: e.allow } }
    case "PayloadTooLarge":
      return { status: 413, code: "payload_too_large", message: `the body exceeds ${e.limit} bytes`, headers: {} }
    case "RateLimited":
      return { status: 429, code: "rate_limited", message: e.message, headers: retry(e.retryAfterS) }
    case "TooManyInFlight":
      return { status: 429, code: "too_many_in_flight", message: e.message, headers: retry(e.retryAfterS) }
    case "BudgetExhausted":
      return { status: 429, code: "budget_exhausted", message: e.message, headers: retry(e.retryAfterS) }
    case "GlobalBudgetExhausted":
      return { status: 429, code: "global_budget_exhausted", message: e.message, headers: retry(e.retryAfterS) }
    case "Misconfigured":
      return { status: 500, code: "misconfigured", message: e.message, headers: {} }
    case "UpstreamError":
      return { status: 502, code: "upstream_error", message: e.message, headers: {} }
    case "UpstreamTimeout":
      return { status: 504, code: "upstream_timeout", message: e.message, headers: {} }
  }
}

import type { ApiError, ErrorCode } from "../generated";

/**
 * Machine-readable failure kinds for daemon connect / spawn / requests.
 * Doctor screens can branch on `kind` without parsing messages.
 */
export type DaemonErrorKind =
  | "spawn_failed"
  | "daemon_missing"
  | "not_reachable"
  | "unauthorized"
  | "version_mismatch"
  | "rejected"
  | "request_timeout"
  | "disconnected"
  | "token_io"
  | "bad_frame"
  | "internal";

/**
 * Typed error surfaced by the UI API layer (no stringly-typed doctor checks).
 */
export class DaemonError extends Error {
  readonly kind: DaemonErrorKind;
  readonly code?: ErrorCode;
  readonly detail?: string;
  readonly cause?: unknown;

  constructor(
    kind: DaemonErrorKind,
    message: string,
    options?: { code?: ErrorCode; detail?: string; cause?: unknown },
  ) {
    super(message);
    this.name = "DaemonError";
    this.kind = kind;
    this.code = options?.code;
    this.detail = options?.detail;
    this.cause = options?.cause;
  }

  /** Maps a wire {@link ApiError} from hello rejection or request failure. */
  static fromApiError(error: ApiError): DaemonError {
    const kind = kindFromErrorCode(error.code);
    return new DaemonError(kind, error.message, { code: error.code });
  }
}

/**
 * User-visible message from a caught rejection or unknown value.
 */
export function errorMessage(err: unknown): string {
  if (err instanceof Error) {
    return err.message;
  }
  return String(err);
}

function kindFromErrorCode(code: ErrorCode): DaemonErrorKind {
  switch (code) {
    case "unauthorized":
      return "unauthorized";
    case "version_mismatch":
      return "version_mismatch";
    default:
      return "rejected";
  }
}

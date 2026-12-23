import { DaemonError } from "./errors";

/** How often and how long to wait before asking again after a dropped connection. */
export type RetryPolicy = { readonly attempts: number; readonly delayMs: number };

/** Default: 60 retries two seconds apart (about two minutes offline). */
export const DEFAULT_RETRY: RetryPolicy = { attempts: 60, delayMs: 2000 };

/** Error with `name === "AbortError"`, thrown when a transfer is cancelled. */
export function abortError(): Error {
  const error = new Error("Transfer cancelled");
  error.name = "AbortError";
  return error;
}

/** True for the error {@link abortError} makes. */
export function isAbortError(err: unknown): boolean {
  return err instanceof Error && err.name === "AbortError";
}

/** Throws {@link abortError} when `signal` has fired. */
export function throwIfAborted(signal: AbortSignal | undefined): void {
  if (signal?.aborted === true) {
    throw abortError();
  }
}

/**
 * True for a lost connection (socket closed, request failed or timed out),
 * false for an answer from the daemon, which always carries a wire code.
 */
export function isTransportError(err: unknown): boolean {
  return err instanceof DaemonError && err.code == null;
}

/** True when the daemon answered with the given wire code. */
export function hasCode(err: unknown, code: string): boolean {
  return err instanceof DaemonError && err.code === code;
}

/** Resolves after `ms` milliseconds. */
export function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

/**
 * Runs `op`; after a transport error waits `delayMs` and runs it again, up to
 * `attempts` retries, then rethrows the last error. Other errors pass through.
 */
export async function withTransportRetry<T>(
  op: () => Promise<T>,
  retry: RetryPolicy,
  signal?: AbortSignal,
): Promise<T> {
  for (let failures = 0; ; failures += 1) {
    throwIfAborted(signal);
    try {
      return await op();
    } catch (err) {
      if (!isTransportError(err) || failures >= retry.attempts) {
        throw err;
      }
    }
    await sleep(retry.delayMs);
  }
}

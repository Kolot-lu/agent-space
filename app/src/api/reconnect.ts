import { RECONNECT_BACKOFF_MS, RECONNECT_STABLE_MS } from "./constants";

export type ReconnectScheduler = {
  clear: () => void;
  resetAttempts: () => void;
  /** The daemon welcomed the socket: the backoff starts over if it stays open. */
  markOpen: () => void;
  /** Waits and reconnects; returns the wait, or `null` when no reconnect is wanted. */
  schedule: () => number | null;
};

/**
 * Backoff timer for daemon socket reconnect (see {@link RECONNECT_BACKOFF_MS}).
 */
export function createReconnectScheduler(options: {
  autoReconnect: boolean;
  isWanted: () => boolean;
  connect: () => void;
  /** Injected for tests. */
  backoffMs?: readonly number[];
  stableMs?: number;
}): ReconnectScheduler {
  const backoff = options.backoffMs ?? RECONNECT_BACKOFF_MS;
  let attempt = 0;
  let timer: ReturnType<typeof setTimeout> | null = null;
  let stable: ReturnType<typeof setTimeout> | null = null;

  function clear(): void {
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
    }
    if (stable !== null) {
      clearTimeout(stable);
      stable = null;
    }
  }

  function resetAttempts(): void {
    attempt = 0;
  }

  function markOpen(): void {
    clear();
    stable = setTimeout(() => {
      stable = null;
      attempt = 0;
    }, options.stableMs ?? RECONNECT_STABLE_MS);
  }

  function schedule(): number | null {
    clear();
    if (!options.isWanted() || !options.autoReconnect) {
      return null;
    }
    const delay = backoff[Math.min(attempt, backoff.length - 1)] ?? 0;
    attempt += 1;
    timer = setTimeout(() => {
      timer = null;
      options.connect();
    }, delay);
    return delay;
  }

  return { clear, resetAttempts, markOpen, schedule };
}

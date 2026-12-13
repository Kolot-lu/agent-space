import { RECONNECT_BACKOFF_MS } from "./constants";

export type ReconnectScheduler = {
  clear: () => void;
  resetAttempts: () => void;
  schedule: () => void;
};

/**
 * Backoff timer for daemon socket reconnect (see {@link RECONNECT_BACKOFF_MS}).
 */
export function createReconnectScheduler(options: {
  autoReconnect: boolean;
  isWanted: () => boolean;
  connect: () => void;
}): ReconnectScheduler {
  let attempt = 0;
  let timer: ReturnType<typeof setTimeout> | null = null;

  function clear(): void {
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
    }
  }

  function resetAttempts(): void {
    attempt = 0;
  }

  function schedule(): void {
    clear();
    if (!options.isWanted() || !options.autoReconnect) {
      return;
    }
    const delay = RECONNECT_BACKOFF_MS[Math.min(attempt, RECONNECT_BACKOFF_MS.length - 1)];
    attempt += 1;
    timer = setTimeout(() => {
      timer = null;
      options.connect();
    }, delay);
  }

  return { clear, resetAttempts, schedule };
}

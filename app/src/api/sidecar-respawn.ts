/** First wait after a sidecar that did not stay up. */
export const RESPAWN_MIN_MS = 1_000;
/** Longest wait between two start attempts. */
export const RESPAWN_MAX_MS = 30_000;
/** A sidecar that stayed up this long starts the next outage from scratch. */
export const RESPAWN_HEALTHY_MS = 60_000;

/** Time source of {@link createSidecarRespawn}; tests drive it by hand. */
export type RespawnClock = {
  readonly now: () => number;
  /** Runs `run` after `ms`; the returned function cancels it. */
  readonly after: (ms: number, run: () => void) => () => void;
};

const systemClock: RespawnClock = {
  now: () => Date.now(),
  after: (ms, run) => {
    const handle = setTimeout(run, ms);
    return () => clearTimeout(handle);
  },
};

export type SidecarRespawn = {
  /** The sidecar went away: try again (at once after a healthy spell, else after a backoff). */
  readonly trigger: () => void;
  /** Tries now, replacing a pending retry; resolves when the attempt finished. */
  readonly runNow: () => Promise<void>;
  /** No further attempts (the app is quitting). */
  readonly stop: () => void;
};

/**
 * Restarts a sidecar that exited. `attempt` resolves true once the sidecar runs. Failed or
 * short-lived restarts wait 1 s, 2 s, 4 s … up to 30 s; a sidecar that stayed up for 60 s
 * resets the wait.
 */
export function createSidecarRespawn(options: {
  readonly attempt: () => Promise<boolean>;
  readonly clock?: RespawnClock;
}): SidecarRespawn {
  const clock = options.clock ?? systemClock;
  let wait = 0;
  let upSince: number | null = null;
  let cancel: (() => void) | null = null;
  let stopped = false;
  let running = false;

  function nextWait(): number {
    if (upSince != null && clock.now() - upSince >= RESPAWN_HEALTHY_MS) {
      wait = 0;
    }
    const current = wait;
    wait = current === 0 ? RESPAWN_MIN_MS : Math.min(current * 2, RESPAWN_MAX_MS);
    return current;
  }

  function schedule(): void {
    if (stopped || cancel != null || running) {
      return;
    }
    cancel = clock.after(nextWait(), () => {
      cancel = null;
      void runNow();
    });
  }

  async function runNow(): Promise<void> {
    if (stopped || running) {
      return;
    }
    cancel?.();
    cancel = null;
    running = true;
    let up = false;
    try {
      up = await options.attempt();
    } catch {
      up = false;
    } finally {
      running = false;
    }
    if (stopped) {
      return;
    }
    if (up) {
      upSince = clock.now();
    } else {
      schedule();
    }
  }

  return {
    trigger: schedule,
    runNow,
    stop: () => {
      stopped = true;
      cancel?.();
      cancel = null;
    },
  };
}

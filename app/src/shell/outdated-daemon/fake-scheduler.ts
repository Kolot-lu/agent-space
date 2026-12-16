import { SAMPLE_AGENTS } from "../../features/workspace";
import type { IdleWatchScheduler } from "./idle-watch";

/**
 * Scheduler for tests: holds the pending callback until `fire()` is called.
 */
export function manualScheduler(): {
  schedule: IdleWatchScheduler;
  isPending: () => boolean;
  fire: () => void;
  clearCount: () => number;
} {
  let pending: (() => void) | null = null;
  let cleared = 0;
  return {
    schedule: (run) => {
      pending = run;
      return {
        clear: () => {
          cleared += 1;
          pending = null;
        },
      };
    },
    isPending: () => pending != null,
    fire: () => {
      const run = pending;
      pending = null;
      run?.();
    },
    clearCount: () => cleared,
  };
}

/** Ids of the sample agents whose status blocks a daemon shutdown, sorted. */
export const BUSY_SAMPLE_AGENT_IDS: readonly string[] = SAMPLE_AGENTS.slice(0, 3)
  .map((agent) => agent.id)
  .sort();

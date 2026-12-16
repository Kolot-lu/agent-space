/** Default pause so a gap between turns does not restart mid-handoff. */
export const OUTDATED_IDLE_DEBOUNCE_MS = 2_000;

export type IdleWatchScheduler = (
  run: () => void,
  ms: number,
) => { clear: () => void };

/**
 * Calls `onIdle` once after agents stay non-busy for `debounceMs`.
 * Going busy again cancels the pending call.
 */
export function createIdleWatch(options: {
  readonly onIdle: () => void;
  readonly debounceMs?: number;
  readonly schedule?: IdleWatchScheduler;
}) {
  const debounceMs = options.debounceMs ?? OUTDATED_IDLE_DEBOUNCE_MS;
  const schedule: IdleWatchScheduler =
    options.schedule ??
    ((run, ms) => {
      const id = setTimeout(run, ms);
      return { clear: () => clearTimeout(id) };
    });
  let pending: { clear: () => void } | null = null;

  function noteAnyBusy(anyBusy: boolean): void {
    if (anyBusy) {
      pending?.clear();
      pending = null;
      return;
    }
    if (pending != null) {
      return;
    }
    pending = schedule(() => {
      pending = null;
      options.onIdle();
    }, debounceMs);
  }

  function dispose(): void {
    pending?.clear();
    pending = null;
  }

  return { noteAnyBusy, dispose };
}

export type IdleWatch = ReturnType<typeof createIdleWatch>;

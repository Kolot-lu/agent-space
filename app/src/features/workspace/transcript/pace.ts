/**
 * Runs `run` for requests that come close together at most once per `interval` ms. The first
 * run waits only for the current turn to end, and the last request is always served.
 */
export function createPacer(run: () => void, interval: number) {
  let timer: ReturnType<typeof setTimeout> | null = null;
  let lastRun = -Infinity;

  function request(): void {
    if (timer != null) {
      return;
    }
    timer = setTimeout(
      () => {
        timer = null;
        lastRun = Date.now();
        run();
      },
      Math.max(0, lastRun + interval - Date.now()),
    );
  }

  /** Drops a run that is still waiting. */
  function cancel(): void {
    if (timer != null) {
      clearTimeout(timer);
      timer = null;
    }
  }

  return { request, cancel };
}

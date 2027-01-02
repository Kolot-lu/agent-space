import { errorMessage } from "../api";

/** Where a busy run reports its state; the owner can be gone before the run ends. */
export interface BusyRun {
  readonly isAlive: () => boolean;
  readonly busy: { set(value: boolean): void };
  readonly fail: (message: string) => void;
}

/**
 * Runs `work` with the busy flag on the caller's side already set. A failure is reported and the
 * busy flag is cleared, both only while the owner is still alive.
 */
export async function runBusy(run: BusyRun, work: () => Promise<void>): Promise<void> {
  try {
    await work();
  } catch (caught) {
    if (run.isAlive()) {
      run.fail(errorMessage(caught));
    }
  } finally {
    if (run.isAlive()) {
      run.busy.set(false);
    }
  }
}

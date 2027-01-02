import { errorMessage } from "../../api";

type Flag<T> = { (): T; set: (value: T) => void };

/**
 * Wraps one daemon change so only one runs at a time: the busy flag is on while it runs, the
 * error holds a failure, and the answer says whether the change went through.
 */
export function createBusyChange(busy: Flag<boolean>, error: Flag<string | null>) {
  return async function change(work: () => Promise<unknown>): Promise<boolean> {
    if (busy()) {
      return false;
    }
    busy.set(true);
    error.set(null);
    try {
      await work();
      return true;
    } catch (err) {
      error.set(errorMessage(err));
      return false;
    } finally {
      busy.set(false);
    }
  };
}

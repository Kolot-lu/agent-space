import { errorMessage } from "../../api";

type Setter<T> = { readonly set: (value: T) => void };

/**
 * Runs a screen reload: toggles `loading`, records a failure in `error`, and
 * stays silent once the screen is gone (`alive` is false).
 */
export async function runGuardedLoad(
  guard: {
    readonly alive: () => boolean;
    readonly loading: Setter<boolean>;
    readonly error: Setter<string | null>;
  },
  work: () => Promise<void>,
): Promise<void> {
  guard.loading.set(true);
  try {
    await work();
    if (guard.alive()) {
      guard.error.set(null);
    }
  } catch (caught) {
    if (guard.alive()) {
      guard.error.set(errorMessage(caught));
    }
  } finally {
    if (guard.alive()) {
      guard.loading.set(false);
    }
  }
}

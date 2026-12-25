import { cleanup, untracked } from "nsh";
import { errorMessage, type DaemonClient } from "../../api";
import type { ChangesetId, ProjectId } from "../../generated";

export type LoadGate = {
  next: () => number;
  current: () => number;
  bump: () => void;
};

/** Generation counter so a stale load cannot overwrite a newer one. */
export function createLoadGate(): LoadGate {
  let generation = 0;
  return {
    next: () => {
      generation += 1;
      return generation;
    },
    current: () => generation,
    bump: () => {
      generation += 1;
    },
  };
}

type Flag<T> = {
  set: (value: T) => void;
};

/**
 * Runs one load: marks loading, applies the result if this generation is still
 * current, and records a load error otherwise.
 *
 * Callers start loads from effects, so the first signal writes wait one microtask
 * and happen after the effect run, never inside it.
 */
export async function settleLoad<T>(
  gate: LoadGate,
  loading: Flag<boolean>,
  error: Flag<string | null>,
  task: () => Promise<T>,
  apply: (value: T) => void,
): Promise<void> {
  const gen = gate.next();
  const pending = task();
  await Promise.resolve();
  if (gen !== gate.current()) {
    pending.catch(() => undefined);
    return;
  }
  loading.set(true);
  error.set(null);
  try {
    const next = await pending;
    if (gen !== gate.current()) {
      return;
    }
    apply(next);
  } catch (err) {
    if (gen !== gate.current()) {
      return;
    }
    error.set(errorMessage(err));
  } finally {
    if (gen === gate.current()) {
      loading.set(false);
    }
  }
}

/** Reloads when the daemon reports a changeset change for `project`. */
export function bindChangesetReload(
  client: DaemonClient,
  project: () => ProjectId,
  load: () => void,
  gate: LoadGate,
  changeset?: () => ChangesetId,
): void {
  const unsubscribe = client.subscribe((event) => {
    if (event.type !== "changeset_changed") {
      return;
    }
    if (event.project !== untracked(project)) {
      return;
    }
    if (changeset != null && event.changeset !== untracked(changeset)) {
      return;
    }
    load();
  });
  cleanup(() => {
    gate.bump();
    unsubscribe();
  });
}

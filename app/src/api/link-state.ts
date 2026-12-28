import { cleanup, computed, effect, signal, untracked } from "nsh";
import type { DaemonClient } from "./client";

/** Whether `client` can be asked now. A stand-in without a status counts as connected. */
export function linkUp(client: DaemonClient | null | undefined): boolean {
  return client?.status == null || client.status === "open";
}

/**
 * The connection of a client, for views: `up` follows its status, and `returns` counts how
 * often it came back, so what was read before can be read again.
 */
export function watchLink(client: () => DaemonClient | null | undefined) {
  const changes = signal(0);
  const returns = signal(0);
  const current = computed(() => client() ?? null);

  effect(() => {
    const watched = current();
    if (watched == null) {
      return;
    }
    let up = linkUp(watched);
    const stop = watched.watchStatus?.(() => {
      const now = linkUp(watched);
      const back = now && !up;
      up = now;
      // A status can change while a view renders: signals are written afterwards.
      queueMicrotask(() => {
        changes.set(untracked(() => changes()) + 1);
        if (back) {
          returns.set(untracked(() => returns()) + 1);
        }
      });
    });
    cleanup(() => stop?.());
  });

  return {
    up: (): boolean => {
      changes();
      return linkUp(current());
    },
    returns: (): number => returns(),
  };
}

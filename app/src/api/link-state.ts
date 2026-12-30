import { cleanup, computed, effect, signal, untracked } from "nsh";
import type { DaemonClient } from "./client";

/** Whether `client` can be asked now. A stand-in without a status counts as connected. */
export function linkUp(client: DaemonClient | null | undefined): boolean {
  return client?.status == null || client.status === "open";
}

/**
 * The connection of a client, for views: `up` follows its status, and `returns` counts how
 * often it came back or told that events were lost (`resync`), so what was read before can
 * be read again.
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
    // Events the daemon could not deliver: what was read from them may be stale, so it is read
    // again, as after a link that came back. A stand-in client may have no event stream.
    const stopEvents = watched.subscribe?.((event) => {
      if (event.type === "resync") {
        queueMicrotask(() => returns.set(untracked(() => returns()) + 1));
      }
    });
    cleanup(() => {
      stop?.();
      stopEvents?.();
    });
  });

  return {
    up: (): boolean => {
      changes();
      return linkUp(current());
    },
    returns: (): number => returns(),
  };
}

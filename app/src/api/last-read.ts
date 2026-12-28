import type { DaemonClient } from "./client";

/** A view opens one project or agent at a time; older reads are dropped. */
const KEPT_PER_CLIENT = 20;

/**
 * What views last read from a daemon, so one opened while the link is down shows it instead
 * of nothing. Kept per client: it goes away with a removed device.
 */
export function createLastRead<T>() {
  const byClient = new WeakMap<DaemonClient, Map<string, T>>();
  return {
    get: (client: DaemonClient, key: string): T | undefined => byClient.get(client)?.get(key),
    set: (client: DaemonClient, key: string, value: T): void => {
      const kept = byClient.get(client) ?? new Map<string, T>();
      byClient.set(client, kept);
      kept.delete(key);
      kept.set(key, value);
      if (kept.size > KEPT_PER_CLIENT) {
        kept.delete(kept.keys().next().value!);
      }
    },
  };
}

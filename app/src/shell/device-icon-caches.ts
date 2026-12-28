import { createProjectIconCache, type DaemonClient, type ProjectIconCache } from "../api";
import type { ProjectId } from "../generated";

export type DeviceIconCachesDeps = {
  /** The device a project lives on. */
  readonly deviceOf: (project: ProjectId) => string;
  readonly clientOf: (device: string) => DaemonClient | null;
};

/**
 * One icon cache per device: a project's icon is asked from the daemon that has the project,
 * whichever device the open screen works on.
 */
export function createDeviceIconCaches(deps: DeviceIconCachesDeps) {
  const caches = new Map<
    string,
    { client: DaemonClient; cache: ProjectIconCache; unbind: () => void }
  >();

  function cacheOf(device: string): ProjectIconCache | null {
    const client = deps.clientOf(device);
    const found = caches.get(device);
    if (found != null && found.client === client) {
      return found.cache;
    }
    found?.unbind();
    caches.delete(device);
    if (client == null) {
      return null;
    }
    const cache = createProjectIconCache(client);
    caches.set(device, { client, cache, unbind: cache.bindEvents(client) });
    return cache;
  }

  /**
   * A new object over the same caches. Icons on screen ask again when they are given one,
   * and only what is not cached goes to a daemon.
   */
  function view(): ProjectIconCache {
    return {
      getDataUrl: (id) => cacheOf(deps.deviceOf(id))?.getDataUrl(id) ?? Promise.resolve(null),
      invalidate: (id) => {
        for (const entry of caches.values()) {
          entry.cache.invalidate(id);
        }
      },
      dropFailures: () => {
        for (const entry of caches.values()) {
          entry.cache.dropFailures();
        }
      },
      // Each device's cache follows its own client.
      bindEvents: () => () => undefined,
    };
  }

  /** The device is connected again: what failed on it is worth another try. */
  function reconnected(device: string): void {
    caches.get(device)?.cache.dropFailures();
  }

  return { view, reconnected };
}

export type DeviceIconCaches = ReturnType<typeof createDeviceIconCaches>;

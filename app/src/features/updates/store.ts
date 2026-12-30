import { signal } from "nsh";
import {
  applyUpdate,
  cancelUpdate,
  checkForUpdate,
  errorMessage,
  getUpdateStatus,
  onUpdateStateChanged,
  setUpdateSettings,
  type DaemonClient,
} from "../../api";
import type { UpdateSettings, UpdateStatus } from "../../generated";
import type { StoragePort } from "../../shell/notifications/ports";
import { createRemoteMismatches, type MismatchControllerOptions } from "./mismatch";

export type UpdateAction = "check" | "apply" | "cancel" | "settings";

/**
 * Update state of one daemon (this device or a remote one): the last
 * `UpdateStatus`, kept current by `UpdateStateChanged` events, plus the actions.
 */
export type UpdateStoreOptions = {
  /** Where the dismissed result is remembered across restarts. */
  readonly storage?: StoragePort;
  /** Daemon or device this store belongs to; part of the storage key. */
  readonly key?: string;
};

export function createUpdateStore(options: UpdateStoreOptions = {}) {
  const storageKey = `kas.update.dismissed.${options.key ?? "local"}`;
  const status = signal<UpdateStatus | null>(null);
  const error = signal<string | null>(null);
  const busy = signal<UpdateAction | null>(null);
  const dismissedAt = signal<number | null>(null);
  const listeners = new Set<(next: UpdateStatus) => void>();
  let client: DaemonClient | null = null;
  let unsubscribe: (() => void) | null = null;

  function put(next: UpdateStatus): void {
    status.set(next);
    for (const listener of [...listeners]) {
      listener(next);
    }
  }

  async function refresh(): Promise<void> {
    const target = client;
    if (target == null) {
      return;
    }
    try {
      const next = await getUpdateStatus(target);
      if (target === client) {
        put(next);
      }
    } catch (caught) {
      if (target === client) {
        error.set(errorMessage(caught));
      }
    }
  }

  /** Points the store at a daemon connection (again after every reconnect). */
  function bind(next: DaemonClient | null): void {
    unsubscribe?.();
    unsubscribe = null;
    client = next;
    error.set(null);
    void options.storage?.getItem(storageKey).then(
      (saved) => {
        const at = saved == null ? NaN : Number(saved);
        if (Number.isFinite(at) && dismissedAt() == null) {
          dismissedAt.set(at);
        }
      },
      () => undefined,
    );
    if (next == null) {
      return;
    }
    unsubscribe = onUpdateStateChanged(next, put);
    void refresh();
  }

  async function run(action: UpdateAction, work: (c: DaemonClient) => Promise<void>): Promise<boolean> {
    const target = client;
    if (target == null || busy() != null) {
      return false;
    }
    busy.set(action);
    error.set(null);
    try {
      await work(target);
      return true;
    } catch (caught) {
      error.set(errorMessage(caught));
      return false;
    } finally {
      busy.set(null);
    }
  }

  /**
   * Re-reads the daemon's status and, when its last check is older than `maxAgeSec`
   * (or never happened), asks it to check again. A daemon that is busy updating or
   * cannot install is only re-read.
   */
  async function refreshIfStale(maxAgeSec = 6 * 60 * 60, nowSec = Date.now() / 1000): Promise<void> {
    await refresh();
    const current = status();
    if (current == null || current.phase !== "idle" || !current.can_install || busy() != null) {
      return;
    }
    if (current.last_check_at == null || nowSec - current.last_check_at > maxAgeSec) {
      await run("check", async (c) => put(await checkForUpdate(c)));
    }
  }

  return {
    status,
    error,
    refreshIfStale,
    busy,
    bind,
    refresh,
    /** Calls `listener` with every status the daemon reports. */
    subscribe(listener: (next: UpdateStatus) => void): () => void {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    check: () => run("check", async (c) => put(await checkForUpdate(c))),
    apply: (version: string, force = false) =>
      run("apply", async (c) => put(await applyUpdate(c, version, force))),
    cancel: () => run("cancel", async (c) => put(await cancelUpdate(c))),
    setSettings: (patch: Partial<UpdateSettings>) =>
      run("settings", async (c) => {
        const current = status()?.settings;
        if (current == null) {
          return;
        }
        const saved = await setUpdateSettings(c, { ...current, ...patch });
        const latest = status();
        if (latest != null) {
          put({ ...latest, settings: saved });
        }
      }),
    /** Hides the last result (applied / rolled back / failed) until a newer one arrives. */
    dismissResult(): void {
      const at = status()?.last_result?.at ?? null;
      dismissedAt.set(at);
      if (at != null) {
        void options.storage?.setItem(storageKey, String(at)).catch(() => undefined);
      }
    },
    dismissedAt,
    /** The last result unless the user dismissed it. */
    visibleResult(): UpdateStatus["last_result"] {
      const result = status()?.last_result ?? null;
      return result != null && result.at !== dismissedAt() ? result : null;
    },
  };
}

export type UpdateStore = ReturnType<typeof createUpdateStore>;

/** One store per connected daemon: this device plus each remote device on demand. */
export function createUpdateHub(storage?: StoragePort, mismatch?: MismatchControllerOptions) {
  const local = createUpdateStore({ storage, key: "local" });
  const remote = new Map<string, { store: UpdateStore; client: DaemonClient }>();

  /** Store of a remote device, bound to its current client (null when it has none). */
  function of(device: string, client: DaemonClient | null): UpdateStore | null {
    if (client == null) {
      return null;
    }
    const known = remote.get(device);
    if (known != null && known.client === client) {
      return known.store;
    }
    const store = known?.store ?? createUpdateStore({ storage, key: device });
    store.bind(client);
    remote.set(device, { store, client });
    return store;
  }

  function dispose(): void {
    local.bind(null);
    for (const { store } of remote.values()) {
      store.bind(null);
    }
    remote.clear();
  }

  const mismatches = createRemoteMismatches(mismatch ?? { updateApp: async () => undefined });

  return { local, of, dispose, mismatches };
}

export type UpdateHub = ReturnType<typeof createUpdateHub>;

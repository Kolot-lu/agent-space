import { signal, untracked } from "nsh";
import {
  connectSidecar,
  createRemoteClient,
  defaultDaemonDataDir,
  deviceOps,
  ensureSidecarRunning,
  forwardOps,
  errorMessage,
  hasStoredDevices,
  type DaemonClient,
  type ForwardOps,
  type SidecarClient,
} from "../../api";
import { readSidecarToken } from "../../api";
import { createSidecarRespawn, type RespawnClock } from "../../api/sidecar-respawn";
import { ALL_DEVICES, LOCAL_DEVICE, type DeviceEntry } from "./model";
import { loadDeviceNeedsYou, sortNeedsYou, type NeedsYouItem } from "./needs-you";
import { createDeviceRegistry, type DeviceRegistry } from "./registry";
import { resyncDevice } from "./resync";

/** "Synced N events · M items need you" after a link came back. */
export type SyncNote = {
  readonly device: string;
  readonly deviceName: string;
  readonly events: number;
  readonly needsYou: number;
};

export type DeviceSessionOptions = {
  readonly localName: string;
  readonly localClient: () => DaemonClient | null;
  readonly localVersion: () => string | null;
  /** Test seam: replaces starting `kas connect`. */
  readonly connect?: () => Promise<{ sidecar: SidecarClient; token: string } | null>;
  /** Test seam: replaces making sure `kas connect` runs again after it exited with its daemon. */
  readonly ensureSidecar?: () => Promise<unknown>;
  /** Test seam: the clock behind the sidecar restart backoff. */
  readonly respawnClock?: RespawnClock;
  readonly createClient?: Parameters<typeof createDeviceRegistry>[0]["createClient"];
  /** A remote daemon rejected the hello for a protocol mismatch and offers a maintenance session. */
  readonly onMismatch?: (device: string, client: DaemonClient) => void;
  /** A remote daemon welcomed the app again: the protocols match. */
  readonly onMatch?: (device: string) => void;
  /** Called whenever the set of online clients may have changed. */
  readonly onSync?: () => void;
  /** Called when the session starts (once the local daemon is connected). */
  readonly onStart?: () => void;
};

async function connectIfDevices(): Promise<{ sidecar: SidecarClient; token: string } | null> {
  const dataDir = defaultDaemonDataDir();
  if (!(await hasStoredDevices(dataDir))) {
    return null;
  }
  const sidecar = await connectSidecar(dataDir);
  return { sidecar, token: await readSidecarToken(dataDir) };
}

const ensureDefaultSidecar = () => ensureSidecarRunning({ dataDir: defaultDaemonDataDir() });

/**
 * Devices of the app: registry of per-device clients, the switcher filter, the
 * combined "needs you" list and the reconnect notes.
 */
export function createDeviceSession(options: DeviceSessionOptions) {
  const filter = signal<string>(ALL_DEVICES);
  const needsYouByDevice = signal<Readonly<Record<string, readonly NeedsYouItem[]>>>({});
  const notes = signal<readonly SyncNote[]>([]);
  const linkError = signal<string | null>(null);
  const watched = new Map<string, { client: DaemonClient; stop: () => void }>();
  /** Follows each client's link, to count only what connected devices hold. */
  const links = new Map<string, { client: DaemonClient; stop: () => void }>();
  /** Loads per device: an older answer must not replace a newer one. */
  const loads = new Map<string, number>();
  let token = "";
  let sidecar: SidecarClient | null = null;
  let unlink: (() => void) | null = null;
  let starting: Promise<void> | null = null;
  const forwards = signal<ForwardOps | undefined>(undefined);

  const registry: DeviceRegistry = createDeviceRegistry({
    localName: options.localName,
    localClient: options.localClient,
    localVersion: options.localVersion,
    onChange: () => sync(),
    onMismatch: options.onMismatch,
    onMatch: options.onMatch,
    createClient:
      options.createClient ??
      ((device, hooks) =>
        createRemoteClient({
          device: device.id,
          token,
          onOutcome: hooks.onOutcome,
          onWelcome: hooks.onWelcome,
          onError: hooks.onError,
        })),
    onReconnected: (device, client, tracker) => {
      void resyncDevice(client, device, tracker).then(
        (result) => {
          setNeedsYou(device.id, result.needsYou);
          notes.set([
            ...notes().filter((n) => n.device !== device.id),
            { device: device.id, deviceName: device.name, events: result.events, needsYou: result.needsYou.length },
          ]);
        },
        () => undefined,
      );
    },
  });

  function setNeedsYou(id: string, items: readonly NeedsYouItem[]): void {
    needsYouByDevice.set({ ...needsYouByDevice(), [id]: items });
  }

  async function refreshNeedsYou(entry: DeviceEntry): Promise<void> {
    const client = registry.client(entry.id);
    if (client == null || client.status !== "open") {
      return;
    }
    const load = (loads.get(entry.id) ?? 0) + 1;
    loads.set(entry.id, load);
    try {
      const items = await loadDeviceNeedsYou(client, entry);
      if (loads.get(entry.id) === load && watched.get(entry.id)?.client === client) {
        setNeedsYou(entry.id, items);
      }
    } catch (error) {
      linkError.set(errorMessage(error));
    }
  }

  /**
   * Watches online devices for permission / question changes; drops watchers of gone devices
   * and of clients that were replaced.
   */
  function sync(): void {
    options.onSync?.();
    const entries = registry.entries();
    // "Reconnected" is no longer true of a device whose link is gone again.
    const kept = notes().filter((n) => entries.some((e) => e.id === n.device && e.state === "online"));
    if (kept.length !== notes().length) {
      notes.set(kept);
    }
    for (const [id, found] of [...links]) {
      if (registry.client(id) !== found.client) {
        found.stop();
        links.delete(id);
      }
    }
    for (const entry of entries) {
      const client = registry.client(entry.id);
      if (client == null || links.has(entry.id)) {
        continue;
      }
      const stop = client.watchStatus?.(() => queueMicrotask(sync)) ?? (() => undefined);
      links.set(entry.id, { client, stop });
    }
    for (const [id, found] of [...watched]) {
      const online =
        entries.some((e) => e.id === id && e.state === "online") && found.client.status === "open";
      if (!online || registry.client(id) !== found.client) {
        found.stop();
        watched.delete(id);
      }
    }
    for (const entry of entries) {
      const client = registry.client(entry.id);
      if (entry.state !== "online" || client?.status !== "open" || watched.has(entry.id)) {
        continue;
      }
      const stop = client.subscribe((event) => {
        if (
          event.type === "permission_saved" ||
          event.type === "question_changed" ||
          event.type === "project_deleted"
        ) {
          void refreshNeedsYou(entry);
        }
      });
      watched.set(entry.id, { client, stop });
      void refreshNeedsYou(entry);
    }
    // A device that is gone or cannot be asked has nothing waiting here.
    const known = untracked(() => needsYouByDevice());
    const stale = Object.keys(known).filter((id) => !watched.has(id));
    if (stale.length > 0) {
      needsYouByDevice.set(
        Object.fromEntries(Object.entries(known).filter(([id]) => watched.has(id))),
      );
    }
  }

  /**
   * The sidecar follows its daemon and exits a few seconds after it stops. While the
   * local daemon answers, a sidecar that is gone is started again; the existing client
   * reconnects to it by itself.
   */
  async function revive(): Promise<boolean> {
    if (options.localClient()?.status !== "open") {
      return false;
    }
    try {
      await (options.ensureSidecar ?? ensureDefaultSidecar)();
      linkError.set(null);
      return true;
    } catch (error) {
      linkError.set(errorMessage(error));
      return false;
    }
  }

  /** Restarts the sidecar after it exited: now, then with a growing wait while it keeps failing. */
  const respawn = createSidecarRespawn({ attempt: revive, clock: options.respawnClock });

  /** Connects to the sidecar once, also when the daemon and a screen ask at the same time. */
  function start(): Promise<void> {
    options.onStart?.();
    if (starting == null) {
      if (sidecar != null) {
        return respawn.runNow();
      }
      starting = link().finally(() => {
        starting = null;
      });
    }
    return starting;
  }

  async function link(): Promise<void> {
    try {
      const found = await (options.connect ?? connectIfDevices)();
      if (found == null) {
        return;
      }
      sidecar = found.sidecar;
      forwards.set(forwardOps(found.sidecar));
      token = found.token;
      linkError.set(null);
      unlink = found.sidecar.onLink((up) => {
        if (!up) {
          respawn.trigger();
        }
      });
      await registry.attach(found.sidecar, deviceOps(found.sidecar));
    } catch (error) {
      linkError.set(errorMessage(error));
    }
  }

  /** Re-reads devices (after the Devices screen changed them); starts the sidecar if needed. */
  async function refresh(): Promise<void> {
    await starting;
    if (sidecar == null) {
      await start();
    } else {
      await registry.reload().catch(() => undefined);
    }
    if (filter() !== ALL_DEVICES && registry.entry(filter()) == null) {
      filter.set(ALL_DEVICES);
    }
  }

  const needsYou = (): NeedsYouItem[] =>
    sortNeedsYou(Object.values(needsYouByDevice()).flat());

  const visibleEntries = (): DeviceEntry[] =>
    registry.entries().filter((e) => filter() === ALL_DEVICES || e.id === filter());

  return {
    registry,
    /** Forward requests once the sidecar is connected. */
    forwards,
    filter,
    notes,
    linkError,
    needsYou,
    visibleEntries,
    /** True when a remote device exists, so the switcher is worth showing. */
    hasRemote: () => registry.entries().length > 1,
    select: (id: string) => filter.set(id),
    dismissNote: (device: string) => notes.set(notes().filter((n) => n.device !== device)),
    offline: () => registry.entries().filter((e) => e.state === "offline"),
    start,
    refresh,
    syncWatchers: sync,
    reconnect: async (id: string): Promise<void> => {
      await sidecar?.request({ type: "reconnect_device", device: id }).catch(() => undefined);
    },
    dispose: () => {
      watched.forEach((found) => found.stop());
      watched.clear();
      links.forEach((found) => found.stop());
      links.clear();
      respawn.stop();
      registry.dispose();
      unlink?.();
      sidecar?.stop();
    },
    isLocal: (id: string) => id === LOCAL_DEVICE,
  };
}

export type DeviceSession = ReturnType<typeof createDeviceSession>;

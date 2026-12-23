import { signal } from "nsh";
import type { DaemonClient, DaemonError, DeviceOps, SidecarClient } from "../../api";
import type { DevicePermission, DeviceRecord, DeviceStatus, Event, Outcome } from "../../generated";
import {
  LOCAL_DEVICE,
  linkState,
  versionDiffers,
  type DeviceEntry,
} from "./model";
import { createSeqTracker, type SeqTracker } from "./seq-tracker";

export type RemoteHooks = {
  readonly onError: (error: DaemonError) => void;
  readonly onWelcome: (info: { daemonVersion: string }) => void;
  readonly onOutcome: (outcome: Outcome) => void;
};

export type DeviceRegistryOptions = {
  /** Display name of this machine. */
  readonly localName: string;
  readonly localClient: () => DaemonClient | null;
  /** Daemon version of this laptop's own daemon, when known. */
  readonly localVersion: () => string | null;
  /** Builds the client for one remote device; never starts it. */
  readonly createClient: (device: DeviceRecord, hooks: RemoteHooks) => DaemonClient;
  /** A remote link came back after having been up before. */
  /** The device's daemon rejected the hello for a protocol mismatch (its socket stays open). */
  readonly onMismatch?: (device: string, client: DaemonClient) => void;
  /** The device's daemon welcomed the app. */
  readonly onMatch?: (device: string) => void;
  /** Called whenever the device list, a status or a link changes. */
  readonly onChange?: () => void;
  readonly onReconnected: (device: DeviceEntry, client: DaemonClient, tracker: SeqTracker) => void;
};

type Live = {
  readonly client: DaemonClient;
  readonly tracker: SeqTracker;
  readonly unsubscribe: () => void;
};

/** One `DaemonClient` per device: this machine directly, every remote one through the sidecar. */
export function createDeviceRegistry(options: DeviceRegistryOptions) {
  const records = signal<readonly DeviceRecord[]>([]);
  const statuses = signal<Readonly<Record<string, DeviceStatus>>>({});
  const versions = signal<Readonly<Record<string, string>>>({});
  const live = new Map<string, Live>();
  let stops: Array<() => void> = [];
  let ops: DeviceOps | null = null;

  const setStatus = (id: string, status: DeviceStatus): void => {
    statuses.set({ ...statuses(), [id]: status });
    options.onChange?.();
  };

  function entries(): DeviceEntry[] {
    const local: DeviceEntry = {
      id: LOCAL_DEVICE,
      name: options.localName,
      local: true,
      state: options.localClient()?.status === "open" ? "online" : "connecting",
      path: null,
      rttMs: null,
      offlineSince: null,
      lastSeen: null,
      daemonVersion: options.localVersion(),
      updateAvailable: false,
    };
    const remote = records().map((record): DeviceEntry => {
      const status = statuses()[record.id];
      const version = versions()[record.id] ?? null;
      return {
        id: record.id,
        name: record.name,
        local: false,
        state: linkState(status),
        path: status?.state === "online" ? status.path : null,
        rttMs: status?.state === "online" ? status.rtt_ms : null,
        offlineSince: status?.state === "offline" ? status.since : null,
        lastSeen: record.last_seen ?? null,
        daemonVersion: version,
        updateAvailable: versionDiffers(options.localVersion(), version),
      };
    });
    return [local, ...remote];
  }

  function entry(id: string): DeviceEntry | undefined {
    return entries().find((e) => e.id === id);
  }

  /** Client of a device; remote clients exist while the device is registered. */
  function client(id: string): DaemonClient | null {
    return id === LOCAL_DEVICE ? options.localClient() : (live.get(id)?.client ?? null);
  }

  function open(record: DeviceRecord): void {
    const tracker = createSeqTracker();
    const state = { welcomed: false } as { welcomed: boolean };
    const created: DaemonClient = options.createClient(record, {
      onOutcome: tracker.observeOutcome,
      onError: (error) => {
        if (error.kind === "version_mismatch") {
          options.onMismatch?.(record.id, created);
        }
      },
      onWelcome: (info) => {
        options.onMatch?.(record.id);
        versions.set({ ...versions(), [record.id]: info.daemonVersion });
        const again = state.welcomed;
        queueMicrotask(() => options.onChange?.());
        state.welcomed = true;
        const current = entry(record.id);
        if (again && current != null) {
          options.onReconnected(current, created, tracker);
        }
      },
    });
    const unsubscribe = created.subscribe((event: Event) => tracker.observeEvent(event));
    live.set(record.id, { client: created, tracker, unsubscribe });
    created.start();
  }

  function close(id: string): void {
    const found = live.get(id);
    found?.unsubscribe();
    found?.client.dispose();
    live.delete(id);
  }

  /** Aligns clients with the device list: adds new, removes gone. */
  function applyRecords(next: readonly DeviceRecord[]): void {
    records.set(next);
    for (const id of [...live.keys()]) {
      if (!next.some((r) => r.id === id)) {
        close(id);
      }
    }
    for (const record of next) {
      if (!live.has(record.id)) {
        open(record);
      }
    }
  }

  async function reload(): Promise<void> {
    if (ops == null) {
      return;
    }
    const [list, current] = await Promise.all([ops.list(), ops.statuses()]);
    statuses.set(Object.fromEntries(current.map((s) => [s.device, s.status])));
    applyRecords(list);
    options.onChange?.();
  }

  /** Follows the sidecar: device list, status events, control-link resets. */
  async function attach(sidecar: SidecarClient, deviceOps: DeviceOps): Promise<void> {
    ops = deviceOps;
    stops.push(
      sidecar.subscribe((event) => {
        if (event.type === "device_status_changed") {
          setStatus(event.device, event.status);
        }
      }),
    );
    stops.push(
      sidecar.onLink((up) => {
        if (up) {
          void reload().catch(() => undefined);
        }
      }),
    );
    await reload();
  }

  function dispose(): void {
    stops.forEach((stop) => stop());
    stops = [];
    for (const id of [...live.keys()]) {
      close(id);
    }
  }

  /** Permission the device granted this laptop, or null for this device / unknown ids. */
  function permissionOf(id: string): DevicePermission | null {
    return records().find((r) => r.id === id)?.permission ?? null;
  }

  return { entries, entry, permissionOf, client, attach, reload, dispose, tracker: (id: string) => live.get(id)?.tracker ?? null };
}

export type DeviceRegistry = ReturnType<typeof createDeviceRegistry>;

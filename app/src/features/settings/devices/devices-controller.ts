import { cleanup, signal } from "nsh";
import { errorMessage, type DeviceOps, type SidecarClient } from "../../../api";
import type { DeviceRecord, DeviceStatus, Transport } from "../../../generated";
import { runGuardedLoad } from "../guarded-load";

export type DevicesController = {
  readonly devices: () => readonly DeviceRecord[];
  readonly statuses: () => Readonly<Record<string, DeviceStatus>>;
  readonly loading: () => boolean;
  readonly error: () => string | null;
  /** Error of the last card action, with the device id it belongs to. */
  readonly actionError: () => { readonly device: string; readonly message: string } | null;
  /** False while the control socket is down. */
  readonly linkUp: () => boolean;
  readonly reload: () => Promise<void>;
  readonly rename: (device: string, name: string) => Promise<boolean>;
  readonly reconnect: (device: string) => Promise<void>;
  readonly remove: (device: string, revokeRemote: boolean) => Promise<boolean>;
  readonly setTransport: (device: string, transport: Transport) => Promise<boolean>;
  /** Adds a freshly paired device to the list and its status. */
  readonly added: (device: DeviceRecord) => void;
  readonly renamed: (device: DeviceRecord) => void;
};

/** Loads devices and live statuses, follows `DeviceStatusChanged`, reloads on reconnect. */
export function createDevicesController(
  sidecar: SidecarClient,
  ops: DeviceOps,
  /** Called after a device was added, renamed, removed or got another connection. */
  onChanged: () => void = () => undefined,
): DevicesController {
  const devices = signal<DeviceRecord[]>([]);
  const statuses = signal<Record<string, DeviceStatus>>({});
  const loading = signal(true);
  const error = signal<string | null>(null);
  const actionError = signal<{ device: string; message: string } | null>(null);
  const linkUp = signal(sidecar.status() === "open");
  let alive = true;

  const reload = (): Promise<void> =>
    runGuardedLoad({ alive: () => alive, loading, error }, async () => {
      const [list, entries] = await Promise.all([ops.list(), ops.statuses()]);
      if (alive) {
        devices.set(list);
        statuses.set(Object.fromEntries(entries.map((e) => [e.device, e.status])));
      }
    });

  const stopEvents = sidecar.subscribe((event) => {
    if (event.type === "device_status_changed") {
      statuses.set({ ...statuses(), [event.device]: event.status });
    }
  });
  const stopLink = sidecar.onLink((up) => {
    linkUp.set(up);
    if (up) {
      void reload();
    }
  });
  cleanup(() => {
    alive = false;
    stopEvents();
    stopLink();
  });
  void reload();

  const attempt = async <T>(device: string, work: () => Promise<T>): Promise<T | null> => {
    actionError.set(null);
    try {
      return await work();
    } catch (caught) {
      actionError.set({ device, message: errorMessage(caught) });
      return null;
    }
  };
  const replaceRecord = (next: DeviceRecord): void => {
    devices.set(devices().map((d) => (d.id === next.id ? next : d)));
    onChanged();
  };

  return {
    devices,
    statuses,
    loading,
    error,
    actionError,
    linkUp,
    reload,
    rename: async (device, name) => {
      const next = await attempt(device, () => ops.rename(device, name.trim()));
      if (next != null) {
        replaceRecord(next);
      }
      return next != null;
    },
    reconnect: async (device) => {
      if ((await attempt(device, () => ops.reconnect(device))) !== null) {
        statuses.set({ ...statuses(), [device]: { state: "connecting" } });
      }
    },
    remove: async (device, revokeRemote) => {
      const done = await attempt(device, () => ops.remove(device, revokeRemote));
      if (done !== null) {
        devices.set(devices().filter((d) => d.id !== device));
        onChanged();
      }
      return done !== null;
    },
    setTransport: async (device, transport) => {
      const next = await attempt(device, () => ops.setTransport(device, transport));
      if (next != null) {
        replaceRecord(next);
        statuses.set({ ...statuses(), [device]: { state: "connecting" } });
      }
      return next != null;
    },
    added: (device) => {
      devices.set([...devices().filter((d) => d.id !== device.id), device]);
      onChanged();
      void ops.statuses().then(
        (entries) => {
          if (alive) {
            statuses.set(Object.fromEntries(entries.map((e) => [e.device, e.status])));
          }
        },
        () => undefined,
      );
    },
    renamed: replaceRecord,
  };
}

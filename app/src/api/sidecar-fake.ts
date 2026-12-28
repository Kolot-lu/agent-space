import type {
  ControlEvent,
  ControlOutcome,
  ControlOutput,
  ControlRequest,
  DevicePermission,
  DeviceRecord,
  DeviceStatus,
  ForwardRecord,
} from "../generated";
import type { ConnStatus } from "./client";
import type { SidecarClient } from "./sidecar-client";

export type FakeSidecarOptions = {
  readonly devices?: readonly DeviceRecord[];
  readonly statuses?: Readonly<Record<string, DeviceStatus>>;
  /** Makes `add_device` fail with this daemon-style message. */
  readonly addError?: string;
  /** Permission the daemon grants a newly added device. */
  readonly grant?: DevicePermission;
  /** What a newly added daemon calls itself. */
  readonly daemonName?: string;
  /** Forwards that exist from the start. */
  readonly forwards?: readonly ForwardRecord[];
  /** Makes `open_forward` / `close_forward` fail with this sidecar-style message. */
  readonly forwardError?: string;
  /** Called for every request, with pairing codes redacted. */
  readonly onRequest?: (request: ControlRequest) => void;
};

export type FakeSidecar = SidecarClient & {
  /** Pushes a sidecar event to subscribers. */
  readonly emit: (event: ControlEvent) => void;
  /** Requests seen so far, with pairing codes redacted. */
  readonly log: () => readonly ControlRequest[];
  /** Simulates the control socket dropping or coming back. */
  readonly setLink: (up: boolean) => void;
  readonly devices: () => readonly DeviceRecord[];
  readonly forwards: () => readonly ForwardRecord[];
  /** Replaces the forwards without an event; emit `forwards_changed` to tell subscribers. */
  readonly setForwards: (next: readonly ForwardRecord[]) => void;
};

const ok = (output: ControlOutput): ControlOutcome => ({ status: "success", output });
const fail = (message: string): ControlOutcome => ({
  status: "failure",
  error: { code: "bad_request", message },
});

/** In-memory sidecar for unit tests and screenshots (no sockets, no process). */
export function createFakeSidecar(options: FakeSidecarOptions = {}): FakeSidecar {
  let devices = [...(options.devices ?? [])];
  const statuses = new Map(Object.entries(options.statuses ?? {}));
  let forwards = [...(options.forwards ?? [])];
  const log: ControlRequest[] = [];
  const events = new Set<(event: ControlEvent) => void>();
  const links = new Set<(up: boolean) => void>();
  let status: ConnStatus = "open";
  let nextId = 1;

  const find = (id: string): DeviceRecord | undefined => devices.find((d) => d.id === id);
  const replace = (next: DeviceRecord): ControlOutcome => {
    devices = devices.map((d) => (d.id === next.id ? next : d));
    return ok({ type: "device", device: next });
  };

  const handle = (request: ControlRequest): ControlOutcome => {
    switch (request.type) {
      case "list_devices":
        return ok({ type: "devices", devices });
      case "device_status_now":
        return ok({
          type: "statuses",
          statuses: devices.map((d) => ({
            device: d.id,
            status: statuses.get(d.id) ?? { state: "connecting" },
          })),
        });
      case "add_device": {
        if (options.addError != null) {
          return fail(options.addError);
        }
        const device: DeviceRecord = {
          id: `fake-device-${nextId++}`,
          // As the sidecar does: no label means the daemon's own name.
          name: request.name === "" ? (options.daemonName ?? "build-box") : request.name,
          daemon_key: "ZmFrZS1kYWVtb24ta2V5",
          transport: request.transport,
          permission: options.grant ?? "full",
          added_at: 1_700_000_000_000,
        };
        devices = [...devices, device];
        statuses.set(device.id, { state: "online", path: "ssh", rtt_ms: 38 });
        return ok({ type: "device", device });
      }
      case "rename_device": {
        const device = find(request.device);
        return device == null ? fail("no such device") : replace({ ...device, name: request.name });
      }
      case "set_transport": {
        const device = find(request.device);
        return device == null
          ? fail("no such device")
          : replace({ ...device, transport: request.transport });
      }
      case "remove_device":
        devices = devices.filter((d) => d.id !== request.device);
        return ok({ type: "removed", revoked_remote: request.revoke_remote });
      case "reconnect_device":
        statuses.set(request.device, { state: "connecting" });
        return ok({ type: "done" });
      case "list_forwards":
        return ok({
          type: "forwards",
          forwards: forwards.filter((f) => request.device == null || f.device === request.device),
        });
      case "open_forward": {
        if (options.forwardError != null) {
          return fail(options.forwardError);
        }
        const local_port = request.local_port ?? request.port;
        const forward: ForwardRecord = {
          device: request.device,
          remote_port: request.port,
          local_port,
          state: "open",
        };
        forwards = [...forwards.filter((f) => f.local_port !== local_port), forward];
        return ok({ type: "forward", forward });
      }
      case "close_forward":
        if (options.forwardError != null) {
          return fail(options.forwardError);
        }
        forwards = forwards.filter(
          (f) => !(f.device === request.device && f.local_port === request.local_port),
        );
        return ok({ type: "done" });
    }
  };

  return {
    start: () => undefined,
    stop: () => undefined,
    status: () => status,
    request: async (request) => {
      const seen = request.type === "add_device" ? { ...request, pair_code: "***" } : request;
      log.push(seen);
      options.onRequest?.(seen);
      return handle(request);
    },
    subscribe: (handler) => {
      events.add(handler);
      return () => {
        events.delete(handler);
      };
    },
    onLink: (handler) => {
      links.add(handler);
      return () => {
        links.delete(handler);
      };
    },
    emit: (event) => {
      if (event.type === "device_status_changed") {
        statuses.set(event.device, event.status);
      }
      events.forEach((h) => h(event));
    },
    log: () => log,
    devices: () => devices,
    forwards: () => forwards,
    setForwards: (next) => {
      forwards = [...next];
    },
    setLink: (up) => {
      status = up ? "open" : "closed";
      links.forEach((h) => h(up));
    },
  };
}

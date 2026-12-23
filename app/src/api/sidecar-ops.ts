import type {
  ControlOutcome,
  ControlOutput,
  DeviceRecord,
  DeviceStatusEntry,
  Transport,
} from "../generated";
import { DaemonError } from "./errors";
import type { SidecarClient } from "./sidecar-client";

type OutputOfType<T extends ControlOutput["type"]> = Extract<ControlOutput, { type: T }>;

export async function expectControl<T extends ControlOutput["type"]>(
  outcome: Promise<ControlOutcome>,
  type: T,
): Promise<OutputOfType<T>> {
  const result = await outcome;
  if (result.status === "failure") {
    throw DaemonError.fromApiError(result.error);
  }
  if (result.output.type !== type) {
    throw new DaemonError("internal", `unexpected sidecar output: ${result.output.type}`);
  }
  return result.output as OutputOfType<T>;
}

/** Typed `/control` requests (§4 of the remote contract). */
export type DeviceOps = {
  readonly list: () => Promise<DeviceRecord[]>;
  readonly statuses: () => Promise<DeviceStatusEntry[]>;
  readonly add: (name: string, transport: Transport, code: string) => Promise<DeviceRecord>;
  readonly rename: (device: string, name: string) => Promise<DeviceRecord>;
  readonly setTransport: (device: string, transport: Transport) => Promise<DeviceRecord>;
  readonly remove: (device: string, revokeRemote: boolean) => Promise<boolean>;
  readonly reconnect: (device: string) => Promise<void>;
};

export function deviceOps(client: SidecarClient): DeviceOps {
  return {
    list: async () =>
      (await expectControl(client.request({ type: "list_devices" }), "devices")).devices,
    statuses: async () =>
      (await expectControl(client.request({ type: "device_status_now" }), "statuses")).statuses,
    add: async (name, transport, code) =>
      (
        await expectControl(
          client.request({ type: "add_device", name, transport, pair_code: code }),
          "device",
        )
      ).device,
    rename: async (device, name) =>
      (await expectControl(client.request({ type: "rename_device", device, name }), "device"))
        .device,
    setTransport: async (device, transport) =>
      (
        await expectControl(
          client.request({ type: "set_transport", device, transport }),
          "device",
        )
      ).device,
    remove: async (device, revokeRemote) =>
      (
        await expectControl(
          client.request({ type: "remove_device", device, revoke_remote: revokeRemote }),
          "removed",
        )
      ).revoked_remote,
    reconnect: async (device) => {
      await expectControl(client.request({ type: "reconnect_device", device }), "done");
    },
  };
}

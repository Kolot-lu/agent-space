import type { DaemonClient, ForwardOps } from "../../api";
import type { WorkspaceDevice } from "../../features/workspace";
import type { DeviceRegistry } from "./registry";

/**
 * The remote device `client` talks to, with the permission it granted this laptop;
 * `undefined` for this device or a device the registry no longer knows.
 */
export function currentDevice(
  registry: Pick<DeviceRegistry, "entry" | "permissionOf">,
  client: DaemonClient,
  forwards?: ForwardOps,
): WorkspaceDevice | undefined {
  const id = client.device;
  const entry = id == null ? undefined : registry.entry(id);
  if (id == null || entry == null) {
    return undefined;
  }
  return { name: entry.name, viewOnly: registry.permissionOf(id) === "view_only", forwards };
}

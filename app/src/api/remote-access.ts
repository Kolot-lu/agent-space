import type {
  DevicePermission,
  PairedClientDto,
  PairingCodeDto,
  RemoteAuditDto,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/** The daemon-side "access to this device" commands (`/ui`). */
export type RemoteAccessApi = {
  readonly createPairingCode: (
    permission: DevicePermission,
    name?: string,
  ) => Promise<PairingCodeDto>;
  readonly listPairedClients: () => Promise<PairedClientDto[]>;
  readonly revokeClient: (key: string) => Promise<void>;
  readonly listRemoteAudit: (limit: number, client?: string) => Promise<RemoteAuditDto[]>;
};

export function remoteAccess(client: DaemonClient): RemoteAccessApi {
  return {
    createPairingCode: async (permission, name) =>
      expectOutput(
        await client.request({
          type: "create_pairing_code",
          permission,
          ...(name != null && name !== "" ? { name } : {}),
        }),
        "pairing_code",
        "create_pairing_code",
      ).code,
    listPairedClients: async () =>
      expectOutput(
        await client.request({ type: "list_paired_clients" }),
        "paired_clients",
        "list_paired_clients",
      ).clients,
    revokeClient: async (key) => {
      expectOutput(
        await client.request({ type: "revoke_client", key }),
        "done",
        "revoke_client",
      );
    },
    listRemoteAudit: async (limit, client_) =>
      expectOutput(
        await client.request({
          type: "list_remote_audit",
          limit,
          ...(client_ != null ? { client: client_ } : {}),
        }),
        "remote_audit",
        "list_remote_audit",
      ).entries,
  };
}

import { createDaemonClient, type DaemonClient, type DaemonClientOptions } from "./client";
import { deviceUiUrl } from "./constants";

/** True for a client that talks to a remote device through the sidecar. */
export function isRemoteClient(client: DaemonClient | null | undefined): boolean {
  return client?.device != null;
}

export type RemoteClientOptions = Omit<DaemonClientOptions, "url" | "device" | "token"> & {
  /** Remote device id (`DeviceRecord.id`). */
  readonly device: string;
  /** Sidecar token (`connect.token`); never logged. */
  readonly token: string;
};

/** One client on `ws://127.0.0.1:7430/devices/<id>/ui`; the UI protocol is unchanged. */
export function createRemoteClient(options: RemoteClientOptions): DaemonClient {
  return createDaemonClient({
    ...options,
    url: deviceUiUrl(options.device),
  });
}

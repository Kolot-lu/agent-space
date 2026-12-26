import type { ConnStatus, DaemonClient } from "../api";
import type { BackgroundSession } from "./background";
import { createClientBinding } from "./client-binding";
import { LOCAL_DEVICE } from "./devices/model";
import { createNotifiedDevices } from "./notifications/session-notify";
import { createOutdatedDaemonController } from "./outdated-daemon";
import { createProjectDevices } from "./project-devices";
import { connectDaemon, type ConnectOptions } from "./session-connect";
import type { DoctorLoadState } from "./session-loads";
import { createUpdatesSession } from "./updates-session";

type Settable<T> = { set: (value: T) => void; (): T };

export type SessionConnectorDeps = {
  readonly doctorState: DoctorLoadState;
  readonly status: { set: (value: ConnStatus) => void };
  readonly detail: { set: (value: string) => void };
  readonly daemonMissing: { set: (value: string | null) => void };
  readonly projectsError: Settable<string | null>;
  readonly projectsLoading: { set: (value: boolean) => void };
  readonly localClient: Settable<DaemonClient | null>;
  readonly localVersion: { set: (value: string | null) => void };
  readonly activeDevice: () => string;
  readonly clientRef: { set: (value: DaemonClient | null) => void };
  readonly screen: () => string;
  readonly outdatedDaemon: ReturnType<typeof createOutdatedDaemonController>;
  readonly updates: ReturnType<typeof createUpdatesSession>;
  readonly clientBinding: ReturnType<typeof createClientBinding>;
  readonly devices: ReturnType<typeof createNotifiedDevices>;
  readonly projectDevices: ReturnType<typeof createProjectDevices>;
  readonly background: Pick<BackgroundSession, "bindClient" | "connectFailed">;
};

/** Builds the function that (re)connects the local daemon and wires a ready client. */
export function createSessionConnector(
  deps: SessionConnectorDeps,
): (connect?: ConnectOptions) => Promise<void> {
  const { outdatedDaemon, updates, clientBinding, devices, projectDevices } = deps;
  return function connectSession(connect?: ConnectOptions): Promise<void> {
    return connectDaemon({
      ...deps.doctorState,
      status: deps.status,
      detail: deps.detail,
      daemonMissing: deps.daemonMissing,
      projectsError: deps.projectsError,
      projectsLoading: deps.projectsLoading,
      clientRef: deps.localClient,
      onDaemonSource: (source) => updates.daemonSource.set(source),
      onEnsureResult: (result) => {
        outdatedDaemon.applyEnsureResult(result);
      },
      onConnectFailed: (message) => {
        outdatedDaemon.applyConnectFailed(message);
        deps.background.connectFailed(message);
      },
      onMismatch: (client) => {
        void updates.mismatch.begin(client);
      },
      onClientReady: (client, info) => {
        deps.localVersion.set(info.daemonVersion);
        deps.background.bindClient(client, info.run);
        updates.mismatch.clear();
        updates.hub.local.bind(client);
        clientBinding.reset();
        if (deps.activeDevice() === LOCAL_DEVICE) {
          deps.clientRef.set(client);
          clientBinding.bind(client);
        }
        outdatedDaemon.bindClient(client);
        devices.syncWatchers();
        void devices.start().then(() => {
          const screen = deps.screen();
          if (screen === "projects" || screen === "workspace") {
            void projectDevices.loadAll();
          }
        });
      },
    }, connect);
  };
}

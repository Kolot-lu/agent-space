import {
  createDaemonClient,
  defaultDaemonDataDir,
  ensureDaemonRunning,
  errorMessage,
  loadOrCreateUiToken,
  type ConnStatus,
  type DaemonClient,
} from "../api";
import { loadDoctor, type DoctorLoadState } from "./session-loads";

type ConnectState = DoctorLoadState & {
  readonly status: { set: (value: ConnStatus) => void };
  readonly detail: { set: (value: string) => void };
  readonly projectsError: { set: (value: string | null) => void; (): string | null };
  readonly doctorError: { set: (value: string | null) => void; (): string | null };
  readonly doctorLoading: { set: (value: boolean) => void };
  readonly projectsLoading: { set: (value: boolean) => void };
  readonly clientRef: { set: (value: DaemonClient | null) => void };
  readonly onClientReady?: (client: DaemonClient) => void;
};

/**
 * Ensure the daemon is up, open a client, and load Doctor + provider setup on welcome.
 */
export function connectDaemon(state: ConnectState): void {
  state.doctorLoading.set(true);
  void (async () => {
    try {
      const dataDir = defaultDaemonDataDir();
      const token = await loadOrCreateUiToken(dataDir);
      state.detail.set("ensuring daemon");
      await ensureDaemonRunning({ dataDir, token });
      const client = createDaemonClient({
        token,
        onStatus: (next) => {
          state.status.set(next);
          if (next === "closed" || next === "error") {
            state.doctorError.set(state.doctorError() ?? "daemon connection lost");
            state.projectsError.set(state.projectsError() ?? "daemon connection lost");
          }
        },
        onError: (error) => {
          state.detail.set(`${error.kind}: ${error.message}`);
          state.doctorError.set(error.message);
          state.projectsError.set(error.message);
        },
        onWelcome: (info) => {
          state.detail.set(`daemon ${info.daemonVersion}`);
          void loadDoctor(state, client);
          state.onClientReady?.(client);
        },
      });
      state.clientRef.set(client);
      client.start();
    } catch (error) {
      state.status.set("error");
      const message = errorMessage(error);
      state.detail.set(message);
      state.doctorError.set(message);
      state.projectsError.set(message);
      state.doctorLoading.set(false);
      state.projectsLoading.set(false);
    }
  })();
}

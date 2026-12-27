import process from "process";
import {
  createDaemonClient,
  defaultDaemonDataDir,
  ensureDaemonRunning,
  DaemonError,
  installCommand,
  errorMessage,
  loadOrCreateUiToken,
  type ConnStatus,
  type DaemonSource,
  type DaemonClient,
  type DaemonRunInfo,
  type EnsureDaemonOptions,
  type EnsureDaemonResult,
} from "../api";
import { loadDoctor, type DoctorLoadState } from "./session-loads";

type ConnectState = DoctorLoadState & {
  readonly status: { set: (value: ConnStatus) => void };
  readonly detail: { set: (value: string) => void };
  readonly projectsError: { set: (value: string | null) => void; (): string | null };
  readonly doctorError: { set: (value: string | null) => void; (): string | null };
  readonly doctorLoading: { set: (value: boolean) => void };
  /** Install command while the daemon program is missing; null otherwise. */
  readonly daemonMissing?: { set: (value: string | null) => void };
  readonly projectsLoading: { set: (value: boolean) => void };
  readonly clientRef: {
    set: (value: DaemonClient | null) => void;
    (): DaemonClient | null;
  };
  /** Which `kas` the lookup chose (also shown in Doctor). */
  readonly onDaemonSource?: (source: DaemonSource) => void;
  readonly onEnsureResult?: (result: EnsureDaemonResult) => void;
  /** Spawn/connect failed before a client was opened. */
  readonly onConnectFailed?: (message: string) => void;
  /** The daemon rejected the hello because the protocols differ. */
  readonly onMismatch?: (client: DaemonClient) => void;
  readonly onClientReady?: (
    client: DaemonClient,
    info: { daemonVersion: string; run: DaemonRunInfo },
  ) => void;
  /** Injected for tests. */
  readonly ensure?: (options: EnsureDaemonOptions) => Promise<EnsureDaemonResult>;
  readonly loadToken?: (dataDir: string) => Promise<string>;
  readonly createClient?: typeof createDaemonClient;
};

/** How one (re)connect treats an outdated daemon. */
export type ConnectOptions = {
  /** The user confirmed stopping its work: the restart uses a forced shutdown. */
  readonly forceShutdown?: boolean;
  /** Open a new client even over a working one: the daemon is about to restart. */
  readonly replaceClient?: boolean;
};

/**
 * Ensure the daemon is up, open a client, and load Doctor + provider setup on welcome.
 * An open connection is kept unless ensure started another daemon.
 * Resolves after ensure + client start (or after a connect failure is reported).
 */
export function connectDaemon(state: ConnectState, connect: ConnectOptions = {}): Promise<void> {
  state.doctorLoading.set(true);
  return (async () => {
    try {
      const dataDir = defaultDaemonDataDir();
      const token = await (state.loadToken ?? loadOrCreateUiToken)(dataDir);
      state.daemonMissing?.set(null);
      const open = state.clientRef()?.status === "open";
      if (!open) {
        state.detail.set("ensuring daemon");
      }
      const ensureResult = await (state.ensure ?? ensureDaemonRunning)({
        dataDir,
        token,
        forceShutdown: connect.forceShutdown,
        onSource: state.onDaemonSource,
      });
      state.onEnsureResult?.(ensureResult);
      const previous = state.clientRef();
      const sameDaemon = ensureResult.kind !== "spawned" && ensureResult.kind !== "restarted";
      if (sameDaemon && !connect.replaceClient && previous?.status === "open") {
        if (state.doctorError() != null) {
          void loadDoctor(state, previous);
        } else {
          state.doctorLoading.set(false);
        }
        return;
      }
      previous?.dispose();
      const client = (state.createClient ?? createDaemonClient)({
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
          if (error.kind === "version_mismatch") {
            state.onMismatch?.(client);
          }
        },
        onDrop: ({ reason }) => {
          state.detail.set(`connection lost: ${reason}`);
        },
        onWelcome: (info) => {
          state.detail.set(`daemon ${info.daemonVersion}`);
          void loadDoctor(state, client);
          state.onClientReady?.(client, { daemonVersion: info.daemonVersion, run: info.run });
        },
      });
      state.clientRef.set(client);
      client.start();
    } catch (error) {
      state.status.set("error");
      if (error instanceof DaemonError && error.kind === "daemon_missing") {
        state.daemonMissing?.set(error.detail ?? installCommand(process.platform));
      }
      const message = errorMessage(error);
      state.detail.set(message);
      state.doctorError.set(message);
      state.projectsError.set(message);
      state.doctorLoading.set(false);
      state.projectsLoading.set(false);
      state.onConnectFailed?.(message);
    }
  })();
}

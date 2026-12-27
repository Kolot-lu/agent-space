import process from "process";
import { signal } from "nsh";
import { mustStopBeforeAppInstall, stopDaemon, type DaemonClient, type DaemonSource } from "../api";
import {
  createAppUpdater,
  createMismatchController,
  createUpdateHub,
  createUpdatesController,
  type AppUpdater,
} from "../features/updates";
import { currentInstance } from "../api/instance";
import { nshStorage } from "./notifications";

export type UpdatesSessionDeps = {
  readonly localClient: () => DaemonClient | null;
  readonly platform?: string;
  /** Development instance; default from the env. */
  readonly isolated?: boolean;
};

/**
 * Everything update-related the shell owns: one store per daemon, the app's own
 * updater, the banner controller and the version-mismatch flow. On Windows the app
 * stops a bundled daemon before it installs its own update, so the installer can
 * replace `kas.exe`. An isolated instance offers no updates (`offered` is false).
 */
export function createUpdatesSession(
  deps: UpdatesSessionDeps,
  makeApp: (beforeInstall: () => Promise<void>) => AppUpdater = (beforeInstall) =>
    createAppUpdater({ beforeInstall }),
) {
  const daemonSource = signal<DaemonSource | null>(null);
  const app = makeApp(async () => {
    if (!mustStopBeforeAppInstall(daemonSource(), deps.platform ?? process.platform)) {
      return;
    }
    const client = deps.localClient();
    if (client == null) {
      return;
    }
    if ((await stopDaemon(client, false)) === "busy") {
      throw new Error("The background daemon is busy; stop its work, then update the app.");
    }
  });
  const hub = createUpdateHub(nshStorage, { updateApp: () => app.installNow() });
  const controller = createUpdatesController({ store: hub.local, app });
  const mismatch = createMismatchController({ updateApp: () => app.installNow() });
  const offered = !(deps.isolated ?? currentInstance().isolated);
  return { offered, hub, app, controller, mismatch, daemonSource };
}

export type UpdatesSession = ReturnType<typeof createUpdatesSession>;

import {
  createAppUpdater,
  createMismatchController,
  createUpdateHub,
  createUpdatesController,
  type AppUpdater,
} from "../features/updates";
import { nshStorage } from "./notifications";

/**
 * Everything update-related the shell owns: one store per daemon, the app's own
 * updater, the banner controller and the version-mismatch flow.
 */
export function createUpdatesSession(app: AppUpdater = createAppUpdater()) {
  const hub = createUpdateHub(nshStorage, { updateApp: () => app.installNow() });
  const controller = createUpdatesController({ store: hub.local, app });
  const mismatch = createMismatchController({ updateApp: () => app.installNow() });
  return { hub, app, controller, mismatch };
}

export type UpdatesSession = ReturnType<typeof createUpdatesSession>;

import { signal } from "nsh";
import {
  checkForUpdate,
  downloadUpdate,
  installAndRestart,
  installOnQuit,
  type AppUpdate,
} from "nsh/updater";
import { errorMessage } from "../../api";
import { appUpdateCheckBannerError } from "./check-error";

/** The slice of `nsh/updater` the app uses; replaced in tests. */
export type UpdaterApi = {
  readonly check: () => Promise<AppUpdate | null>;
  readonly download: (onProgress: (percent: number) => void) => Promise<void>;
  readonly installOnQuit: () => Promise<void>;
  readonly installAndRestart: () => Promise<void>;
};

export const APP_CHECK_INTERVAL_MS = 6 * 60 * 60 * 1000;

export function nshUpdaterApi(): UpdaterApi {
  return {
    check: () => checkForUpdate(),
    download: (onProgress) =>
      downloadUpdate(({ received, total }) => {
        onProgress(total != null && total > 0 ? Math.round((received / total) * 100) : 0);
      }),
    installOnQuit,
    installAndRestart,
  };
}

export type AppUpdaterStage = "idle" | "checking" | "downloading" | "staged" | "installing";

export type AppUpdaterOptions = {
  readonly api?: UpdaterApi;
  readonly intervalMs?: number;
  /** Replaces `setInterval` in tests; returns the cancel function. */
  readonly every?: (run: () => void, ms: number) => () => void;
  /** Runs right before the app installs and restarts; a rejection cancels the install. */
  readonly beforeInstall?: () => Promise<void>;
};

/**
 * Updates the app itself through the nsh updater: a quiet check at start and every
 * 6 h, the download right away, and "install on quit" as the default. Installing now
 * restarts the app.
 */
export function createAppUpdater(options: AppUpdaterOptions = {}) {
  const api = options.api ?? nshUpdaterApi();
  const update = signal<AppUpdate | null>(null);
  const stage = signal<AppUpdaterStage>("idle");
  const percent = signal(0);
  const error = signal<string | null>(null);
  let downloaded = false;
  let stopTimer: (() => void) | null = null;

  async function fetchAndStage(): Promise<void> {
    if (stage() !== "idle" && stage() !== "staged") {
      return;
    }
    stage.set("checking");
    try {
      const found = await api.check();
      update.set(found);
      if (found == null || !found.canInstall) {
        stage.set("idle");
        return;
      }
      stage.set("downloading");
      percent.set(0);
      await api.download(percent.set);
      downloaded = true;
      await api.installOnQuit();
      stage.set("staged");
    } catch (caught) {
      error.set(appUpdateCheckBannerError(caught));
      stage.set("idle");
    }
  }

  /** Quiet check; never throws. */
  function check(): Promise<void> {
    error.set(null);
    return fetchAndStage();
  }

  /** Starts the periodic check; returns the stop function. */
  function start(): () => void {
    stopTimer?.();
    void check();
    const every =
      options.every ??
      ((run, ms) => {
        const handle = setInterval(run, ms);
        return () => clearInterval(handle);
      });
    stopTimer = every(() => void check(), options.intervalMs ?? APP_CHECK_INTERVAL_MS);
    return () => {
      stopTimer?.();
      stopTimer = null;
    };
  }

  /** Installs the staged update and restarts. Resolves only when that failed. */
  async function installNow(): Promise<void> {
    if (update() == null || stage() === "installing") {
      return;
    }
    stage.set("installing");
    try {
      if (!downloaded) {
        await api.download(percent.set);
        downloaded = true;
      }
      await options.beforeInstall?.();
      await api.installAndRestart();
    } catch (caught) {
      error.set(errorMessage(caught));
      stage.set("staged");
    }
  }

  return { update, stage, percent, error, check, start, installNow };
}

export type AppUpdater = ReturnType<typeof createAppUpdater>;

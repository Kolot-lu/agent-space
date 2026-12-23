import { computed, signal } from "nsh";
import type { UpdateStatus } from "../../generated";
import type { AppUpdater } from "./app-updater";
import {
  bannerView,
  type BannerActionId,
  type BannerView,
} from "./banner-model";
import type { UpdateStore } from "./store";

export type UpdatesControllerOptions = {
  readonly store: UpdateStore;
  readonly app: AppUpdater;
};

/**
 * Ties the local daemon's update state and the app's own update into one banner.
 * "Update now" applies the daemon first, then restarts the app into its update.
 */
export function createUpdatesController(options: UpdatesControllerOptions) {
  const { store, app } = options;
  const confirmForce = signal(false);
  /** Result time the app install waits behind (set while the daemon applies first). */
  let appAfterDaemon: number | null = null;

  const view = computed<BannerView | null>(() => {
    const update = app.update();
    return bannerView({
      status: store.status(),
      result: store.visibleResult(),
      app:
        update == null || !update.canInstall
          ? null
          : { version: update.version, busy: app.stage() === "installing" },
    });
  });

  store.subscribe((status) => {
    const waitingFrom = appAfterDaemon;
    const result = status.last_result;
    if (waitingFrom == null || result == null || result.at < waitingFrom) {
      return;
    }
    appAfterDaemon = null;
    if (result.outcome.type === "applied") {
      void app.installNow();
    }
  });

  function daemonReady(status: UpdateStatus | null): status is UpdateStatus & { available: string } {
    return status != null && status.phase === "ready" && status.available != null;
  }

  async function updateNow(): Promise<void> {
    const status = store.status();
    if (daemonReady(status)) {
      if (app.update() != null) {
        appAfterDaemon = Math.floor(Date.now() / 1000);
      }
      const started = await store.apply(status.available, false);
      if (!started) {
        appAfterDaemon = null;
      }
      return;
    }
    await app.installNow();
  }

  async function press(id: BannerActionId): Promise<void> {
    switch (id) {
      case "update_now":
        await updateNow();
        return;
      case "force":
        confirmForce.set(true);
        return;
      case "cancel":
        await store.cancel();
        return;
      case "dismiss":
        store.dismissResult();
        return;
    }
  }

  /** Confirmed "Stop agents and update now". */
  async function confirmForceUpdate(): Promise<void> {
    confirmForce.set(false);
    const version = store.status()?.available;
    if (version != null) {
      await store.apply(version, true);
    }
  }

  return {
    view,
    press,
    confirmForce,
    confirmForceUpdate,
    cancelForce: () => confirmForce.set(false),
    /** Muted inline error under the banner. */
    error: () => store.error() ?? store.status()?.error ?? app.error(),
    store,
    app,
  };
}

export type UpdatesController = ReturnType<typeof createUpdatesController>;

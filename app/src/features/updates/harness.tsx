import { Text, View, effect, untracked } from "nsh";
import { mountInWindow } from "./harness-mount";
import { UpdateBanner } from "./banner";
import { ForceUpdateSheet } from "./force-sheet";
import { createAppUpdater, type UpdaterApi } from "./app-updater";
import { createUpdatesController } from "./controller";
import { createUpdateFake } from "./fake-daemon";
import {
  APPLIED,
  APPLIED_PARTIAL,
  APPLYING,
  CANNOT_INSTALL,
  DOWNLOADING,
  DRAINING,
  FAILED,
  READY,
  ROLLED_BACK,
  SAMPLE_NOW_MS,
  sampleStatus,
} from "./fixtures";
import { createUpdateStore } from "./store";
import { DataSettings } from "../settings/data/data-settings";
import { createDataSettingsController } from "../settings/data/controller";
import { sampleBackupList } from "../../../tests/data-settings-sample";
import type { UpdateStatus } from "../../generated";

export type UpdatesView =
  | "ready"
  | "ready-manual"
  | "draining"
  | "force-confirm"
  | "downloading"
  | "applying"
  | "applied"
  | "applied-partial"
  | "rolled-back"
  | "failed"
  | "app-only"
  | "error-line"
  | "settings"
  | "settings-manual"
  | "settings-cannot-install";

const STATUS: Record<UpdatesView, UpdateStatus> = {
  ready: READY,
  "ready-manual": { ...READY, settings: { check: true, install: "manual" } },
  draining: DRAINING,
  "force-confirm": DRAINING,
  downloading: DOWNLOADING,
  applying: APPLYING,
  applied: APPLIED,
  "applied-partial": APPLIED_PARTIAL,
  "rolled-back": ROLLED_BACK,
  failed: FAILED,
  "app-only": sampleStatus(),
  "error-line": { ...sampleStatus(), error: "The release signature could not be verified." },
  settings: READY,
  "settings-manual": { ...READY, settings: { check: true, install: "manual" } },
  "settings-cannot-install": CANNOT_INSTALL,
};

const APP_ONLY_API: UpdaterApi = {
  check: async () => ({ version: "0.8.0", url: "https://example.invalid/app", canInstall: true, shell: false }),
  download: async () => undefined,
  installOnQuit: async () => undefined,
  installAndRestart: async () => undefined,
};

/** Mounts the update banner, or Settings › Data with the Updates card, in one state. */
export function mountUpdatesHarness(view: UpdatesView): void {
  function Harness() {
    const fake = createUpdateFake(STATUS[view]);
    const store = createUpdateStore();
    const app = createAppUpdater({
      api: view === "app-only" ? APP_ONLY_API : { ...APP_ONLY_API, check: async () => null },
    });
    void app.check();
    const controller = createUpdatesController({ store, app });
    effect(() => {
      if (fake.ready()) {
        untracked(() => {
          store.bind(fake.client);
          if (view === "force-confirm") {
            controller.confirmForce.set(true);
          }
        });
      }
    });
    const isSettings = view.startsWith("settings");
    const data = createDataSettingsController({
      getClient: () => fake.client,
      reconnectDaemon: async () => undefined,
      nowMs: () => SAMPLE_NOW_MS,
    });
    data.seed(sampleBackupList());
    return (
      <View testID="updates-harness" class="flex-1 bg-background">
        <Text testID="updates-harness-log" class="absolute h-px w-px opacity-0">
          {fake.commandLog() === "" ? "no-command" : fake.commandLog()}
        </Text>
        <If when={!isSettings}>
          <UpdateBanner controller={controller} agentLabel={(id) => `Agent ${id.slice(-1).toUpperCase()}`} />
          <ForceUpdateSheet controller={controller} />
          <View class="flex-1" />
        </If>
        <If when={isSettings && fake.ready()}>
          <DataSettings
            client={fake.client}
            reconnectDaemon={async () => undefined}
            controller={data}
            updates={controller}
          />
        </If>
      </View>
    );
  }
  mountInWindow(Harness);
}

import { Text, View, cleanup, signal } from "nsh";
import type { DaemonClient } from "../../../api";
import type { Project } from "../../../generated";
import type { SemanticSearchController } from "../../memory";
import {
  Banner,
  Button,
  Chip,
  IconButton,
  Panel,
  TextInput,
  displayHomePath,
  loadWhen,
} from "../../../ui";
import { UpdatesSettings, type UpdatesController } from "../../updates";
import { FieldError } from "../field-error";
import { SettingsPage } from "../settings-page";
import { BackupTable } from "./backup-table";
import {
  createDataSettingsController,
  type DataSettingsController,
} from "./controller";
import { formatByteSize } from "./format";
import { RestoreOverlay } from "./restore-overlay";
import { SemanticSearchRow } from "./semantic-row";
import type { ExportController } from "./export-controller";
import type { ImportController } from "./import-controller";
import { MoveProjects } from "./move-projects-row";

export type DataSettingsProps = {
  readonly client: DaemonClient;
  /** Re-runs ensure-daemon + connect after restore stages a restart. */
  readonly reconnectDaemon: () => void | Promise<void>;
  /** Injected controller for tests and screenshots. */
  readonly controller?: DataSettingsController;
  /** Open project whose Memory screen the index link should open. */
  readonly currentProject?: Project | null;
  readonly onOpenProjectMemory?: (project: Project) => void;
  readonly semanticController?: SemanticSearchController;
  /** Injected controllers for tests and screenshots. */
  readonly exportController?: ExportController;
  readonly importController?: ImportController;
  /** Update status and install settings (shell and screenshots). */
  readonly updates?: UpdatesController;
};

/**
 * Settings › Data: data folder, backups table, restore flow.
 * Reveal in Finder is omitted: nsh `openUrl` rejects `file:` URLs and there is
 * no dedicated reveal API without adding a process capability outside this task.
 */
export function DataSettings(props: DataSettingsProps) {
  const owned = props.controller == null;
  const controller =
    props.controller ??
    createDataSettingsController({
      getClient: () => props.client,
      reconnectDaemon: props.reconnectDaemon,
    });

  loadWhen(
    () => (owned ? props.client : null),
    () => controller.reload(),
  );

  cleanup(() => {
    if (owned) {
      controller.dispose();
    }
  });

  const nowMs = signal(controller.nowMs());
  return (
    <SettingsPage
      testID="data-settings"
      title="Data"
      titleTestID="data-title"
      subtitle="Where Kolot Agent Space keeps its own data and how it is backed up."
    >
      <If when={controller.reconnected() != null}>
        <Banner
          tone="success"
          testID="data-reconnected"
          class="rounded-(--radius) border border-s-done/40"
          actions={
            <IconButton
              icon="x"
              size="sm"
              variant="ghost"
              testID="data-reconnected-dismiss"
              accessibilityLabel="Dismiss"
              onPress={() => controller.dismissReconnected()}
            />
          }
        >
          <Text class="text-[13px] leading-[18px] text-foreground">
            <Text class="font-semibold">Reconnected. </Text>
            {() => controller.reconnected() ?? ""}
          </Text>
        </Banner>
      </If>

      <If when={props.updates}>
        {(updates) => <UpdatesSettings controller={updates()} nowMs={controller.nowMs()} />}
      </If>

      <If when={controller.loading() && controller.list() == null}>
        <Text
          testID="data-loading"
          class="text-[13px] text-muted-foreground"
        >
          Loading backups…
        </Text>
      </If>

      <If when={controller.loadError() != null && controller.list() == null}>
        <Banner
          tone="fail"
          testID="data-load-error"
          class="rounded-(--radius) border border-s-fail/40"
          actions={
            <Button
              label="Try again"
              size="sm"
              testID="data-load-retry"
              onPress={() => {
                void controller.reload();
              }}
            />
          }
        >
          <Text class="text-[13px] leading-[18px] text-foreground">
            <Text class="font-semibold">
              {() => controller.loadError() ?? ""}
            </Text>
          </Text>
        </Banner>
      </If>

      <If when={controller.list()}>
        {(list) => (
          <View class="gap-4">
            <Panel
              testID="data-folder-panel"
              class="px-4 py-3 flex-row items-center gap-4 flex-wrap"
            >
              <View class="flex-1 min-w-[280px] gap-1">
                <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
                  Data folder
                </Text>
                <Text
                  testID="data-folder-path"
                  class="text-[12px] font-mono text-foreground"
                >
                  {() => displayHomePath(list().data_dir)}
                </Text>
              </View>
              <Chip
                label={`Database ${formatByteSize(list().db_size_bytes)}`}
                icon="list"
                testID="data-db-size"
              />
            </Panel>

            <SemanticSearchRow
              client={props.client}
              currentProject={props.currentProject ?? null}
              onOpenProjectMemory={props.onOpenProjectMemory}
              controller={props.semanticController}
            />

            <Panel testID="data-backups-panel" class="px-4 py-3.5 gap-3">
              <View class="gap-0.5">
                <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
                  Backups
                </Text>
                <Text class="text-[13px] leading-[18px] text-muted-foreground">
                  Kolot Agent Space backs up the database before every update, once a
                  day, and when you ask. Your code is never in backups — it
                  stays in your repositories.
                </Text>
              </View>

              <View class="flex-row items-center gap-3 flex-wrap">
                <Button
                  label={
                    controller.backingUp() ? "Backing up…" : "Back up now"
                  }
                  variant="primary"
                  icon="history"
                  testID="data-backup-now"
                  disabled={controller.backingUp()}
                  busy={controller.backingUp()}
                  onPress={() => {
                    void controller.backUpNow();
                  }}
                />
                <View class="flex-row items-center gap-2">
                  <Text class="text-[13px] text-foreground">
                    Keep daily backups
                  </Text>
                  <TextInput
                    value={controller.keepDraft()}
                    testID="data-keep-daily"
                    accessibilityLabel="Keep daily backups, 1 to 60"
                    disabled={controller.keepSaving()}
                    class="w-14 text-center"
                    onChange={(text) => controller.setKeepDraft(text)}
                    onBlur={() => {
                      void controller.commitKeepDaily();
                    }}
                    onSubmit={() => {
                      void controller.commitKeepDaily();
                    }}
                  />
                </View>
                <Text class="text-[12px] text-fg-3 flex-1 min-w-[160px]">
                  Also kept: the last 20 manual backups and the last 5 made
                  before updates, migrations and restores.
                </Text>
              </View>
              <FieldError
                testID="data-keep-daily-error"
                message={controller.keepFieldError()}
              />

              <If when={controller.backupError() != null}>
                <Banner
                  tone="fail"
                  testID="data-backup-error"
                  class="rounded-(--radius) border border-s-fail/40"
                  actions={
                    <Button
                      label="Try again"
                      size="sm"
                      testID="data-backup-retry"
                      onPress={() => {
                        void controller.backUpNow();
                      }}
                    />
                  }
                >
                  <Text class="text-[13px] leading-[18px] text-foreground">
                    <Text class="font-semibold">
                      {() => `Backup failed: ${controller.backupError() ?? ""}`}
                    </Text>
                  </Text>
                </Banner>
              </If>

              <If when={list().items.length > 0}>
                <BackupTable
                  items={list().items}
                  controller={controller}
                  nowMs={nowMs()}
                />
              </If>
              <If when={list().items.length === 0}>
                <View
                  testID="data-backups-empty"
                  class="items-center gap-1.5 px-5 py-5 border border-dashed border-border rounded-(--radius-panel)"
                >
                  <Text class="text-[13px] text-muted-foreground text-center">
                    No backups yet. The first one is made today; you can also
                    back up now.
                  </Text>
                </View>
              </If>
              <MoveProjects
                client={props.client}
                exportController={props.exportController}
                importController={props.importController}
              />
            </Panel>
          </View>
        )}
      </If>

      <RestoreOverlay
        open={controller.restarting()}
        label={controller.restoringLabel()}
      />
    </SettingsPage>
  );
}

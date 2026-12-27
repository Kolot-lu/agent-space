import { Text, View } from "nsh";
import { FolderPicker } from "folder-picker";
import type { DaemonClient } from "../../api";
import type { Project } from "../../generated";
import { EmptyState, Toast, loadWhen } from "../../ui";
import { SettingsPage } from "../settings/settings-page";
import { AsksSection } from "./asks-section";
import { BuildOutputCard } from "./build-output-card";
import { ChangeLocationDialog } from "./change-location";
import {
  createStorageController,
  type StorageController,
} from "./controller";
import { ItemsTable } from "./items-table";
import { KindChips } from "./kind-chips";
import { LocationFooter } from "./location-footer";
import { SummaryCard } from "./summary-card";

export type StorageSettingsProps = {
  readonly client: DaemonClient;
  readonly project: Project;
  readonly controller?: StorageController;
  readonly pickFolder?: (title?: string) => Promise<string | null>;
  readonly nowMs?: () => number;
};

/**
 * Project settings → Storage: accounting, cleanup, and zone location.
 */
export function StorageSettings(props: StorageSettingsProps) {
  const owned = props.controller == null;
  const controller =
    props.controller ??
    createStorageController({
      getClient: () => props.client,
      getProject: () => props.project,
      nowMs: props.nowMs,
      pickFolder:
        props.pickFolder ??
        ((title) => FolderPicker.pickFolder(title ?? null)),
    });

  loadWhen(
    () => (owned ? props.client : null),
    () => {
      controller.bindEvents();
      return controller.reload();
    },
  );

  const report = () => controller.report();
  const hasItems = () =>
    report() != null && !report()!.scanning && report()!.items.length > 0;
  const empty = () =>
    report() != null && !report()!.scanning && report()!.items.length === 0;

  return (
    <View testID="storage-settings" class="flex-1 min-w-0 relative">
      <SettingsPage
        testID="storage-page"
        title="Storage"
        titleTestID="storage-title"
        subtitle={`Extra data agents keep for ${props.project.name}: their own worktrees, build caches, temp folders and saved command output. Your code and its main checkout are not counted here.`}
      >
        <If when={controller.loadError() != null}>
          <Text testID="storage-load-error" class="text-[13px] text-destructive">
            {controller.loadError() ?? ""}
          </Text>
        </If>
        <If when={report()}>
          {(current) => (
            <SummaryCard report={current()} controller={controller} />
          )}
        </If>
        <If when={hasItems()}>
          <KindChips items={report()!.items} controller={controller} />
          <AsksSection controller={controller} />
          <ItemsTable items={report()!.items} controller={controller} />
        </If>
        <If when={empty()}>
          <EmptyState
            testID="storage-empty"
            title="Nothing stored yet."
            description="Agents’ extra worktrees and caches will appear here."
          />
        </If>
        <If when={report()?.build_output}>
          {(output) => (
            <BuildOutputCard output={output()} controller={controller} />
          )}
        </If>
        <If when={report()}>
          {(current) => (
            <LocationFooter root={current().root} controller={controller} />
          )}
        </If>
      </SettingsPage>
      <If when={controller.toast() != null}>
        <Toast
          testID="storage-toast"
          text={controller.toast() ?? ""}
          onDismiss={controller.hideToast}
        />
      </If>
      <ChangeLocationDialog
        projectName={props.project.name}
        totalBytes={report()?.total_bytes ?? 0}
        controller={controller}
      />
    </View>
  );
}

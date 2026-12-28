import { Text, View } from "nsh";
import { Tooltip } from "nsh/base";
import type { BackupInfo } from "../../../generated";
import { Banner, Button, Chip } from "../../../ui";
import type { DataSettingsController } from "./controller";
import {
  backupReasonIcon,
  backupReasonLabel,
  formatBackupWhen,
  formatByteSize,
} from "./format";

const INCOMPATIBLE_HINT =
  "Made by a newer Kolot Agent Space. Update the app to restore it.";

export type BackupTableProps = {
  readonly items: readonly BackupInfo[];
  readonly controller: DataSettingsController;
  readonly nowMs: number;
};

/**
 * Backups table: date, reason, size, restore — with inline confirm / blocked.
 */
export function BackupTable(props: BackupTableProps) {
  return (
    <View
      testID="data-backups-table"
      class="overflow-hidden rounded-(--radius-panel) border border-border bg-card"
    >
      <View class="flex-row items-center px-2.5 py-1.5 border-b border-border bg-surface-2">
        <Text class="w-[26%] shrink-0 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
          Date
        </Text>
        <Text class="min-w-0 flex-1 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
          Reason
        </Text>
        <Text class="w-[14%] shrink-0 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
          Size
        </Text>
        <Text class="w-[100px] shrink-0 text-[11px] font-semibold uppercase tracking-wider text-fg-3 text-right">
          {" "}
        </Text>
      </View>
      <Each of={props.items} key={(item: BackupInfo) => item.name}>
        {(item) => (
          <BackupRows
            item={item()}
            controller={props.controller}
            nowMs={props.nowMs}
          />
        )}
      </Each>
    </View>
  );
}

function BackupRows(props: {
  readonly item: BackupInfo;
  readonly controller: DataSettingsController;
  readonly nowMs: number;
}) {
  const item = props.item;
  const controller = props.controller;
  const when = formatBackupWhen(item.created_at, props.nowMs);
  const isNew = () => controller.highlightedName() === item.name;
  const confirming = () => controller.confirmName() === item.name;
  const blocked = () => {
    const value = controller.blocked();
    return value != null && value.name === item.name ? value : null;
  };
  const muted = !item.compatible;
  const rowClass = [
    "flex-row items-center px-2.5 py-2 border-b border-border",
    muted ? "opacity-60" : "",
    isNew() ? "bg-accent-soft" : "",
  ].join(" ");
  return (
    <View>
      <View testID={`data-backup-row-${item.name}`} class={rowClass}>
        <View class="w-[26%] shrink-0 flex-row items-center gap-2 flex-wrap">
          <Text class="text-[13px] font-mono text-foreground">{when}</Text>
          <If when={isNew()}>
            <Chip label="New" testID={`data-backup-new-${item.name}`} class="bg-accent-soft" />
          </If>
        </View>
        <View class="min-w-0 flex-1 flex-row items-center gap-1.5 flex-wrap pr-2">
          <Chip
            label={backupReasonLabel(item.reason)}
            icon={backupReasonIcon(item.reason)}
            testID={`data-backup-reason-${item.name}`}
          />
          <If when={!item.compatible}>
            <Chip
              label="Newer version"
              testID={`data-backup-newer-${item.name}`}
              class="border border-s-wait text-s-wait"
              accessibilityLabel={INCOMPATIBLE_HINT}
            />
          </If>
        </View>
        <Text class="w-[14%] shrink-0 text-[13px] font-mono text-foreground">
          {formatByteSize(item.size_bytes)}
        </Text>
        <View class="w-[100px] shrink-0 flex-row justify-end">
          <View
            class="flex-row"
            tooltip={
              item.compatible ? undefined : (
                <Tooltip
                  placement="top"
                  class="rounded-(--radius-sm) bg-popover px-2 py-1 border border-border shadow-sm max-w-[280px]"
                >
                  <Text class="text-[12px] text-popover-foreground">
                    {INCOMPATIBLE_HINT}
                  </Text>
                </Tooltip>
              )
            }
          >
            <Button
              label="Restore…"
              size="sm"
              disabled={!item.compatible}
              testID={`data-backup-restore-${item.name}`}
              accessibilityLabel={
                item.compatible
                  ? `Restore backup from ${when}`
                  : `Restore unavailable: ${INCOMPATIBLE_HINT}`
              }
              onPress={
                item.compatible
                  ? () => controller.askRestore(item.name)
                  : undefined
              }
            />
          </View>
        </View>
      </View>
      <If when={confirming()}>
        <View class="px-2.5 pb-2.5 bg-card">
          <Banner
            tone="warn"
            testID="data-restore-confirm"
            accessibilityLabel="Confirm restore"
            class="rounded-(--radius) border border-s-wait/40"
            actions={
              <View class="flex-row items-center gap-1.5">
                <Button
                  label="Cancel"
                  size="sm"
                  testID="data-restore-cancel"
                  onPress={() => controller.cancelRestore()}
                />
                <Button
                  label="Restore"
                  size="sm"
                  variant="primary"
                  testID="data-restore-do"
                  onPress={() => {
                    void controller.confirmRestore();
                  }}
                />
              </View>
            }
          >
            <Text class="text-[13px] leading-[18px] text-foreground">
              {`Restore the backup from ${when}? Kolot Agent Space restarts. Your current data is saved as a backup first, so you can undo this.`}
            </Text>
          </Banner>
        </View>
      </If>
      <If when={blocked()}>
        {(value) => (
          <View class="px-2.5 pb-2.5 bg-card">
            <Banner
              tone="warn"
              icon="pause"
              testID="data-restore-blocked"
              class="rounded-(--radius) border border-s-wait/40"
              actions={
                <Button
                  label="Cancel"
                  size="sm"
                  testID="data-restore-blocked-cancel"
                  onPress={() => controller.cancelRestore()}
                />
              }
            >
              <Text class="text-[13px] leading-[18px] text-foreground">
                <Text class="font-semibold">{value().message}</Text>
              </Text>
            </Banner>
          </View>
        )}
      </If>
    </View>
  );
}

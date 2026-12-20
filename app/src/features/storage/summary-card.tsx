import { Text, View } from "nsh";
import { Menu, MenuItem } from "nsh/base";
import type { StorageReport } from "../../generated";
import {
  Button,
  Icon,
  IconButton,
  LoadingIndicator,
  Panel,
  SegmentedBar,
  displayHomePath,
} from "../../ui";
import {
  diskFreeOfTotal,
  formatRelativeTime,
  formatStorageSize,
} from "./format";
import type { StorageController } from "./controller";

export type SummaryCardProps = {
  readonly report: StorageReport;
  readonly controller: StorageController;
};

/**
 * Storage summary: total, bar, disk, rescan, free-safe actions.
 */
export function SummaryCard(props: SummaryCardProps) {
  const report = () => props.report;
  const controller = props.controller;
  const empty = () =>
    !report().scanning && report().items.length === 0 && report().total_bytes === 0;
  return (
    <Panel
      testID="storage-summary"
      class="px-4 py-3.5 gap-3"
    >
      <If when={report().scanning}>
        <ScanningBody root={displayHomePath(report().root)} />
      </If>
      <If when={!report().scanning && empty()}>
        <EmptySummary report={report()} nowMs={controller.nowMs()} />
      </If>
      <If when={!report().scanning && !empty()}>
        <FilledSummary report={report()} controller={controller} />
      </If>
    </Panel>
  );
}

function ScanningBody(props: { readonly root: string }) {
  return (
    <View testID="storage-scanning" class="gap-3">
      <View class="flex-row items-center gap-2.5">
        <LoadingIndicator testID="storage-scan-spinner" />
        <Text class="text-[13px] font-semibold text-foreground">Scanning…</Text>
        <Text class="flex-1 text-[12px] text-fg-3">
          {`First scan of ${props.root}. This takes a minute.`}
        </Text>
      </View>
      <LoadingIndicator variant="skeleton" testID="storage-scan-skel" />
    </View>
  );
}

function EmptySummary(props: {
  readonly report: StorageReport;
  readonly nowMs: number;
}) {
  return (
    <View testID="storage-empty-summary" class="flex-row items-center gap-2">
      <Icon name="database" size={16} color="fg-2" decorative />
      <Text class="flex-1 text-[13px] text-muted-foreground">
        <Text class="font-semibold text-foreground">0 B</Text>
        {` · Disk: ${diskFreeOfTotal(props.report.volume_free_bytes, props.report.volume_total_bytes)}`}
      </Text>
      <Text class="text-[12px] text-fg-3">
        {`Last scanned ${formatRelativeTime(props.report.scanned_at, props.nowMs)}`}
      </Text>
    </View>
  );
}

function FilledSummary(props: SummaryCardProps) {
  const report = () => props.report;
  const controller = props.controller;
  const canFree = () => report().free_bytes > 0;
  return (
    <View class="gap-3">
      <View class="flex-row items-start gap-4 flex-wrap">
        <View class="flex-1 min-w-[240px] gap-1">
          <Text class="text-[13px] text-muted-foreground">
            In this project’s storage
          </Text>
          <Text
            testID="storage-total"
            class="text-[26px] leading-[30px] font-semibold text-foreground tabular-nums"
          >
            {formatStorageSize(report().total_bytes)}
          </Text>
        </View>
        <View class="items-end gap-1.5">
          <View class="flex-row gap-1.5">
            <If when={canFree()}>
              <Button
                label={`Free safe space (${formatStorageSize(report().free_bytes)})`}
                icon="trash"
                variant="primary"
                testID="storage-free-safe"
                disabled={controller.busy()}
                busy={controller.busy()}
                onPress={() => {
                  void controller.runCleanup("all_free", false);
                }}
              />
            </If>
            <If when={!canFree()}>
              <Button
                label="Nothing safe to free"
                variant="primary"
                disabled
                testID="storage-free-none"
              />
            </If>
            <Menu
              align="end"
              offset={4}
              popupClass="w-[280px] p-1 rounded-(--radius-panel) bg-popover border border-border shadow-lg"
              trigger={
                <IconButton
                  icon="chev-down"
                  testID="storage-cleanup-menu"
                  accessibilityLabel="More cleanup options"
                />
              }
            >
              <MenuItem
                onSelect={() => {
                  void controller.runCleanup("all_free_and_auto", false);
                }}
                class="flex-row items-center gap-2 px-2 py-1.5 rounded-(--radius) hover:bg-surface-2"
              >
                <Icon name="trash" size={14} color="fg-2" decorative />
                <Text class="flex-1 text-[13px] text-foreground">
                  {`Also remove auto items (${formatStorageSize(report().auto_bytes)})`}
                </Text>
              </MenuItem>
              <Text class="px-2 pt-0.5 pb-1.5 text-[12px] text-fg-3">
                Merged worktrees no agent uses. They go in 24 h anyway.
              </Text>
            </Menu>
          </View>
          <View class="flex-row items-center gap-1.5">
            <Text class="text-[12px] text-fg-3">
              {`Last scanned ${formatRelativeTime(report().scanned_at, controller.nowMs())}`}
            </Text>
            <Button
              label="Rescan"
              icon="refresh"
              size="sm"
              variant="ghost"
              testID="storage-rescan"
              onPress={() => {
                void controller.rescan();
              }}
            />
          </View>
        </View>
      </View>
      <SegmentedBar
        testID="storage-bar"
        accessibilityLabel={`Free ${formatStorageSize(report().free_bytes)}, auto-remove ${formatStorageSize(report().auto_bytes)}, keep ${formatStorageSize(report().keep_bytes)}`}
        segments={[
          { value: report().free_bytes, tone: "free" },
          { value: report().auto_bytes, tone: "auto" },
          { value: report().keep_bytes, tone: "keep" },
        ]}
      />
      <Legend report={report()} />
    </View>
  );
}

function Legend(props: { readonly report: StorageReport }) {
  return (
      <View class="flex-row flex-wrap gap-x-4 gap-y-2 items-center">
      <LegendItem tone="free" label="Free" bytes={props.report.free_bytes} hint="safe to remove" />
      <LegendItem tone="auto" label="Auto-remove" bytes={props.report.auto_bytes} hint="goes within 24 h" />
      <LegendItem tone="keep" label="Keep" bytes={props.report.keep_bytes} hint="still needed" />
      <View class="flex-1" />
      <View class="flex-row items-center gap-1.5">
        <Icon name="database" size={12} color="muted-foreground" decorative />
        <Text class="text-[13px] text-muted-foreground">
          {`Disk: ${diskFreeOfTotal(props.report.volume_free_bytes, props.report.volume_total_bytes)}`}
        </Text>
      </View>
    </View>
  );
}

function LegendItem(props: {
  readonly tone: "free" | "auto" | "keep";
  readonly label: string;
  readonly bytes: number;
  readonly hint: string;
}) {
  const dot =
    props.tone === "free"
      ? "bg-s-done"
      : props.tone === "auto"
        ? "bg-accent"
        : "bg-fg-3";
  return (
    <View class="flex-row items-center gap-1.5">
      <View class={["w-2 h-2 rounded-[2px]", dot].join(" ")} />
      <Text class="text-[13px] text-foreground">{props.label}</Text>
      <Text class="text-[13px] font-semibold text-foreground tabular-nums">
        {formatStorageSize(props.bytes)}
      </Text>
      <Text class="text-[13px] text-fg-3">{props.hint}</Text>
    </View>
  );
}

import { Text, View } from "nsh";
import { Tooltip } from "nsh/base";
import type { StorageItem } from "../../generated";
import { Button, Icon, IconButton, Panel } from "../../ui";
import { ClassBadge } from "./class-badge";
import { ConfirmBanner } from "./confirm-banner";
import type { StorageController } from "./controller";
import {
  KEEP_REASON_TIP,
  canRemoveItem,
  formatRelativeTime,
  formatStorageSize,
  keepReasonOf,
  kindIcon,
  kindLabel,
  needsTypedConfirm,
  nestedStoragePath,
  worktreeSubLabel,
} from "./format";
import { visibleStorageRows, type StorageRow } from "./rows";

export type ItemsTableProps = {
  readonly items: readonly StorageItem[];
  readonly controller: StorageController;
};

/**
 * Storage items, largest first, with nested worktree caches.
 */
export function ItemsTable(props: ItemsTableProps) {
  const rows = () =>
    visibleStorageRows(
      props.items,
      props.controller.filter(),
      props.controller.expanded(),
    );
  return (
    <View testID="storage-items" class="gap-2">
      <View class="flex-row items-baseline gap-2">
        <Text class="text-[15px] font-semibold text-foreground">Items</Text>
        <Text class="flex-1 text-[12px] text-fg-3">
          {`${rows().filter((row) => !row.nested).length} · largest first`}
        </Text>
      </View>
      <Panel class="overflow-hidden">
        <HeaderRow />
        <Each of={rows()} key={(row: StorageRow) => row.item.id}>
          {(row) => (
            <ItemBlock row={row()} controller={props.controller} />
          )}
        </Each>
      </Panel>
    </View>
  );
}

function HeaderRow() {
  return (
    <View class="flex-row items-center px-2.5 py-1.5 border-b border-border bg-surface-2">
      <Text class="flex-1 min-w-0 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        Path
      </Text>
      <Text class="w-[72px] shrink-0 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        Owner
      </Text>
      <Text class="w-[64px] shrink-0 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        Size
      </Text>
      <Text class="w-[220px] shrink-0 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        Cleanup
      </Text>
      <Text class="w-[72px] shrink-0 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        Modified
      </Text>
      <Text class="w-[92px] shrink-0 text-[11px] text-right text-fg-3"> </Text>
    </View>
  );
}

function ItemBlock(props: {
  readonly row: StorageRow;
  readonly controller: StorageController;
}) {
  const item = () => props.row.item;
  const typed = () => {
    const current = props.controller.confirm();
    return current?.kind === "typed" && current.itemId === item().id;
  };
  return (
    <View class={props.row.nested ? "bg-surface-2" : ""}>
      <ItemRow row={props.row} controller={props.controller} />
      <If when={typed()}>
        <View class="px-2.5 pb-2.5">
          <ConfirmBanner item={item()} controller={props.controller} typed />
        </View>
      </If>
    </View>
  );
}

function ItemRow(props: {
  readonly row: StorageRow;
  readonly controller: StorageController;
}) {
  const item = () => props.row.item;
  const expandable = () => item().children.length > 0;
  const open = () =>
    props.controller.expanded().has(item().id) ||
    props.controller.filter() === "cache";
  return (
    <View
      testID={`storage-row-${item().id}`}
      class="flex-row items-center px-2.5 py-2 border-b border-border"
    >
      <View
        class="flex-1 min-w-0 flex-row items-center gap-1.5"
        style={{ paddingLeft: props.row.nested ? 26 : 0 }}
      >
        <If when={expandable()}>
          <IconButton
            icon={open() ? "chev-down" : "chev-right"}
            size="sm"
            variant="ghost"
            testID={`storage-expand-${item().id}`}
            accessibilityLabel={`Show what is inside ${item().rel_path}`}
            onPress={() => props.controller.toggleExpanded(item().id)}
          />
        </If>
        <If when={!expandable()}>
          <View class="w-5" />
        </If>
        <Icon
          name={kindIcon(item().kind)}
          size={12}
          color="fg-3"
          accessibilityLabel={kindLabel(item().kind)}
        />
        <View class="min-w-0 flex-1">
          <Text
            class="font-mono text-[12px] text-foreground"
            style={{ numberOfLines: 1 }}
          >
            {rowPath(props.row)}
          </Text>
          <If when={!props.row.nested && worktreeSubLabel(item()) != null}>
            <Text class="text-[12px] text-fg-3" style={{ numberOfLines: 1 }}>
              {worktreeSubLabel(item())}
            </Text>
          </If>
        </View>
      </View>
      <Text
        class="w-[72px] shrink-0 font-mono text-[12px] text-muted-foreground"
        style={{ numberOfLines: 1 }}
      >
        {props.controller.agentName(item().agent)}
      </Text>
      <Text
        class="w-[64px] shrink-0 text-[13px] font-semibold text-foreground tabular-nums"
        style={{ numberOfLines: 1 }}
      >
        {formatStorageSize(item().bytes)}
      </Text>
      <View class="w-[220px] shrink-0 flex-row items-center gap-1.5 flex-wrap pr-2">
        <ClassBadge
          value={item().class}
          nowMs={props.controller.nowMs()}
          testID={`storage-class-${item().id}`}
        />
        <If when={item().approval_requested_by != null}>
          <Text class="text-[12px] text-s-wait">
            {`· ${props.controller.agentName(item().approval_requested_by)} asks to remove`}
          </Text>
        </If>
      </View>
      <Text
        class="w-[72px] shrink-0 text-[12px] text-muted-foreground"
        style={{ numberOfLines: 1 }}
      >
        {formatRelativeTime(item().modified_at, props.controller.nowMs())}
      </Text>
      <View class="w-[92px] shrink-0 items-end">
        <RemoveCell item={item()} controller={props.controller} />
      </View>
    </View>
  );
}

function RemoveCell(props: {
  readonly item: StorageItem;
  readonly controller: StorageController;
}) {
  const item = props.item;
  const locked = item.class.type === "keep" && !needsTypedConfirm(item);
  const danger = needsTypedConfirm(item);
  if (locked) {
    const reason = keepReasonOf(item);
    const tip = reason != null ? KEEP_REASON_TIP[reason] : "Can’t remove";
    return (
      <View
        class="w-full items-end"
        tooltip={
          <Tooltip
            placement="bottom"
            class="rounded-(--radius-sm) bg-popover px-2 py-1 border border-border max-w-[280px]"
          >
            <Text class="text-[12px] text-popover-foreground">{tip}</Text>
          </Tooltip>
        }
      >
        <Button
          label="Remove"
          size="sm"
          class="self-end"
          disabled
          testID={`storage-remove-${item.id}`}
          accessibilityLabel={`Can’t remove: ${tip}`}
        />
      </View>
    );
  }
  return (
    <Button
      label={danger ? "Remove…" : "Remove"}
      size="sm"
      class="self-end"
      variant={danger ? "dangerOutline" : "default"}
      testID={`storage-remove-${item.id}`}
      accessibilityLabel={
        danger ? `Remove ${item.rel_path}, loses work` : `Remove ${item.rel_path}`
      }
      disabled={!canRemoveItem(item) || props.controller.busy()}
      onPress={() => props.controller.requestRemove(item, false)}
    />
  );
}

function rowPath(row: StorageRow): string {
  if (row.nested && row.parentPath != null) {
    return nestedStoragePath(row.item.rel_path, row.parentPath);
  }
  return row.item.rel_path;
}

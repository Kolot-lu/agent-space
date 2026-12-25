import { Text, View } from "nsh";
import { Panel } from "../../ui";
import type { ChangeItemDto } from "../../generated";
import {
  CHANGE_GROUPS,
  groupLabel,
  mapChangeItem,
  pendingItemCount,
  type ChangeGroupId,
  type ChangeItemAction,
} from "./change-item-map";
import { ChangesetItemRow } from "./changeset-item-row";

export type ChangesetGroupsProps = {
  readonly items: readonly ChangeItemDto[];
  readonly why: string;
  readonly acting: boolean;
  readonly onAction: (action: ChangeItemAction, index: number) => void;
};

/**
 * Groups changeset items under Rules, Roles & models, Secrets, Indexing, Autonomy, …
 * Groups with items waiting for approval come first, so sensitive items are never buried.
 */
export function ChangesetGroups(props: ChangesetGroupsProps) {
  return (
    <View class="gap-3">
      <Each of={orderedGroups(props.items)} key={(group) => group}>
        {(group) => (
          <GroupBlock
            group={group()}
            items={itemsIn(props.items, group())}
            why={props.why}
            acting={props.acting}
            onAction={props.onAction}
          />
        )}
      </Each>
    </View>
  );
}

function GroupBlock(props: {
  readonly group: ChangeGroupId;
  readonly items: readonly ChangeItemDto[];
  readonly why: string;
  readonly acting: boolean;
  readonly onAction: (action: ChangeItemAction, index: number) => void;
}) {
  const waiting = () => pendingItemCount(props.items);
  return (
    <If when={props.items.length > 0}>
      <View testID={`changeset-group-${props.group}`} class="gap-1.5">
        <View class="flex-row items-center gap-2">
          <Text class="text-[13px] leading-[18px] font-semibold text-foreground">
            {groupLabel(props.group)}
          </Text>
          <Text class="text-[12px] text-fg-3">{String(props.items.length)}</Text>
          <If when={waiting() > 0}>
            <Text
              testID={`changeset-group-${props.group}-waiting`}
              class="text-[12px] font-medium text-s-wait"
            >
              {waiting() === 1 ? "1 needs approval" : `${waiting()} need approval`}
            </Text>
          </If>
        </View>
        <Panel class="overflow-hidden">
          <Each of={[...props.items]} key={(item) => item.index}>
            {(item) => (
              <ChangesetItemRow
                item={item()}
                why={props.why}
                acting={props.acting}
                onAction={props.onAction}
              />
            )}
          </Each>
        </Panel>
      </View>
    </If>
  );
}

function itemsIn(
  items: readonly ChangeItemDto[],
  group: ChangeGroupId,
): ChangeItemDto[] {
  return items.filter((item) => mapChangeItem(item).group === group);
}

/** Display order: groups with pending items first, otherwise the fixed order. */
export function orderedGroups(items: readonly ChangeItemDto[]): ChangeGroupId[] {
  const waiting = (group: ChangeGroupId) => pendingItemCount(itemsIn(items, group)) > 0;
  return [
    ...CHANGE_GROUPS.filter((group) => waiting(group)),
    ...CHANGE_GROUPS.filter((group) => !waiting(group)),
  ];
}

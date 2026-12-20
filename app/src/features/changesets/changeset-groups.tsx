import { Text, View } from "nsh";
import { Panel } from "../../ui";
import type { ChangeItemDto } from "../../generated";
import {
  CHANGE_GROUPS,
  mapChangeItem,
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
 * Groups changeset items under Rules, Roles & models, Secrets, Indexing, Autonomy.
 */
export function ChangesetGroups(props: ChangesetGroupsProps) {
  return (
    <View class="gap-3">
      <Each of={[...CHANGE_GROUPS]} key={(group) => group}>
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
  const label = () =>
    props.items[0] != null
      ? mapChangeItem(props.items[0]).groupLabel
      : groupTitle(props.group);
  return (
    <If when={props.items.length > 0}>
      <View testID={`changeset-group-${props.group}`} class="gap-1.5">
        <View class="flex-row items-center gap-2">
          <Text class="text-[13px] leading-[18px] font-semibold text-foreground">
            {label()}
          </Text>
          <Text class="text-[12px] text-fg-3">{String(props.items.length)}</Text>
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

function groupTitle(group: ChangeGroupId): string {
  if (group === "rules") {
    return "Rules";
  }
  if (group === "roles") {
    return "Roles & models";
  }
  if (group === "secrets") {
    return "Secrets";
  }
  if (group === "indexing") {
    return "Indexing";
  }
  return "Autonomy";
}

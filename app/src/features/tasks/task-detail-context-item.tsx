import { Text, View } from "nsh";
import type { PackItemView, PackSectionKind } from "../../generated";
import { ListItem } from "../../ui";
import {
  firstLine,
  formatTokenCount,
  isLongItem,
  itemKey,
  sourceLabel,
} from "./task-detail-context";

export type TaskDetailContextItemProps = {
  readonly section: PackSectionKind;
  readonly index: number;
  readonly item: PackItemView;
  readonly expanded: () => boolean;
  readonly onToggle: () => void;
};

/**
 * One pack item: first line, source, tokens; long text expands on click.
 */
export function TaskDetailContextItem(props: TaskDetailContextItemProps) {
  const long = isLongItem(props.item.text);
  const key = itemKey(props.section, props.index, props.item.source);
  const title = firstLine(props.item.text);
  return (
    <View
      testID={`task-context-item-${key}`}
      class="border-b border-line last:border-b-0"
    >
      <ListItem
        testID={`task-context-item-row-${key}`}
        title={title}
        subtitle={sourceLabel(props.item.source, props.section)}
        onPress={long ? props.onToggle : undefined}
        trailing={
          <Text class="text-[12px] leading-[16px] text-muted-foreground tabular-nums">
            {formatTokenCount(props.item.tokens)}
          </Text>
        }
      />
      <If when={props.expanded()}>
        <Text
          testID={`task-context-item-full-${key}`}
          class="px-2.5 pb-2 text-[13px] leading-[18px] text-foreground"
        >
          {props.item.text}
        </Text>
      </If>
    </View>
  );
}

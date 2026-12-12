import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";

export type ListItemProps = {
  readonly title: string;
  readonly subtitle?: string;
  readonly onPress?: () => void;
  readonly selected?: boolean;
  readonly disabled?: boolean;
  readonly testID?: string;
  readonly class?: string;
  readonly leading?: JSX.Element;
  readonly trailing?: JSX.Element;
};

/**
 * Dense list row (≈28–36 px), pressable when `onPress` is set.
 */
export function ListItem(props: ListItemProps) {
  const body = (
    <View class="flex-1 min-w-0 gap-0.5">
      <Text class="text-[13px] leading-[18px] text-foreground truncate">
        {props.title}
      </Text>
      <If when={props.subtitle != null && props.subtitle !== ""}>
        <Text class="text-[12px] leading-[16px] text-muted-foreground truncate">
          {props.subtitle}
        </Text>
      </If>
    </View>
  );
  const rowClass = [
    "flex-row items-center gap-2 min-h-[36px] px-2.5 py-1.5 rounded-(--radius)",
    props.selected ? "bg-accent-soft" : "",
    props.class ?? "",
  ].join(" ");
  if (props.onPress == null) {
    return (
      <View testID={props.testID} class={rowClass}>
        {props.leading}
        {body}
        {props.trailing}
      </View>
    );
  }
  return (
    <NshButton
      onPress={props.onPress}
      disabled={props.disabled}
      selected={props.selected}
      testID={props.testID}
      class={`${rowClass} hover:bg-surface-2 active:bg-surface-3 selected:bg-accent-soft disabled:opacity-50`}
    >
      {props.leading}
      {body}
      {props.trailing}
    </NshButton>
  );
}

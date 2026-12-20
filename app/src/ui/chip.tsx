import { Text, View } from "nsh";
import { Button, Tooltip } from "nsh/base";
import { Icon, type IconName } from "./icons";

export type ChipProps = {
  readonly label: string;
  /** Emphasized trailing value, e.g. a compact token count. */
  readonly value?: string;
  readonly icon?: IconName;
  readonly mono?: boolean;
  readonly testID?: string;
  readonly class?: string;
  readonly accessibilityLabel?: string;
  readonly tooltip?: string;
  readonly selected?: boolean;
  readonly onPress?: () => void;
};

/**
 * Compact label chip (design `.chip`): optional icon, optional mono label,
 * optional emphasized value and tooltip. Pressable when `onPress` is set.
 */
export function Chip(props: ChipProps) {
  const selected = props.selected === true;
  const look = [
    "flex-row items-center gap-1 self-start rounded-(--radius-sm)",
    selected ? "bg-accent-soft" : "bg-surface-3",
    props.onPress != null ? "h-[26px] px-2.5" : "h-(--status-h) px-1.5",
    props.class ?? "",
  ].join(" ");
  const body = (
    <ChipBody
      label={props.label}
      value={props.value}
      icon={props.icon}
      mono={props.mono}
      selected={selected}
    />
  );
  if (props.onPress != null) {
    return (
      <Button
        testID={props.testID}
        accessibilityLabel={chipAccessibilityLabel(props)}
        selected={selected}
        onPress={props.onPress}
        tooltip={chipTooltip(props.tooltip)}
        class={[look, "hover:bg-surface-2"].join(" ")}
      >
        {body}
      </Button>
    );
  }
  return (
    <View
      testID={props.testID}
      accessibilityLabel={chipAccessibilityLabel(props)}
      tooltip={chipTooltip(props.tooltip)}
      class={look}
    >
      {body}
    </View>
  );
}

function ChipBody(props: {
  readonly label: string;
  readonly value?: string;
  readonly icon?: IconName;
  readonly mono?: boolean;
  readonly selected: boolean;
}) {
  const textClass = props.mono
    ? "font-mono text-[11px] text-muted-foreground"
    : props.selected
      ? "text-[11px] text-accent"
      : "text-[11px] text-muted-foreground";
  return (
    <View class="flex-row items-center gap-1">
      <If when={props.icon}>
        {(name) => (
          <Icon
            name={name()}
            size={12}
            color={props.selected ? "accent" : "muted-foreground"}
            decorative
          />
        )}
      </If>
      <If
        when={props.value != null && props.value !== ""}
        else={<Text class={textClass}>{props.label}</Text>}
      >
        <Text class={textClass}>
          {props.label}
          {" "}
          <Text class="text-[11px] font-semibold text-foreground tabular-nums">
            {props.value}
          </Text>
        </Text>
      </If>
    </View>
  );
}

function chipAccessibilityLabel(props: ChipProps): string {
  if (props.accessibilityLabel != null && props.accessibilityLabel !== "") {
    return props.accessibilityLabel;
  }
  if (props.value != null && props.value !== "") {
    return `${props.label} ${props.value}`;
  }
  return props.label;
}

function chipTooltip(text: string | undefined) {
  if (text == null || text === "") {
    return undefined;
  }
  return (
    <Tooltip
      placement="bottom"
      class="rounded-(--radius-sm) bg-popover px-2 py-1 border border-border shadow-sm max-w-[280px]"
    >
      <Text class="text-[12px] text-popover-foreground">{text}</Text>
    </Tooltip>
  );
}

import { Text, View } from "nsh";
import { Tooltip } from "nsh/base";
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
};

/**
 * Compact label chip (design `.chip`): optional icon, optional mono label,
 * optional emphasized value and tooltip.
 */
export function Chip(props: ChipProps) {
  const textClass = props.mono
    ? "font-mono text-[11px] text-muted-foreground"
    : "text-[11px] text-muted-foreground";
  return (
    <View
      testID={props.testID}
      accessibilityLabel={chipAccessibilityLabel(props)}
      tooltip={chipTooltip(props.tooltip)}
      class={[
        "flex-row items-center gap-1 self-start rounded-(--radius-sm)",
        "h-(--status-h) px-1.5 bg-surface-3",
        props.class ?? "",
      ].join(" ")}
    >
      <If when={props.icon}>
        {(name) => (
          <Icon name={name()} size={12} color="muted-foreground" decorative />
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

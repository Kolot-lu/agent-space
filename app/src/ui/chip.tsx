import { Text, View } from "nsh";
import { Button, Tooltip } from "nsh/base";
import { Icon, type IconColorToken, type IconName } from "./icons";

export type ChipTone = "default" | "warning";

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
  /** Allow the label to wrap onto several lines. */
  readonly wrap?: boolean;
  /** Warning uses the waiting-status color and warn icon unless `icon` is set. */
  readonly tone?: ChipTone;
};

/**
 * Compact label chip (design `.chip`): optional icon, optional mono label,
 * optional emphasized value and tooltip. Pressable when `onPress` is set.
 * `wrap` lets a long warning label grow to several lines.
 */
export function Chip(props: ChipProps) {
  const selected = props.selected === true;
  const wrap = props.wrap === true;
  const tone = props.tone ?? "default";
  const look = [
    "flex-row gap-1 rounded-(--radius-sm)",
    wrap ? "items-start w-full max-w-full min-w-0" : "items-center self-start",
    selected ? "bg-accent-soft" : "bg-surface-3",
    chipPad(props.onPress != null, wrap),
    props.class ?? "",
  ].join(" ");
  const body = (
    <ChipBody
      label={props.label}
      value={props.value}
      icon={chipIcon(props.icon, tone)}
      mono={props.mono}
      selected={selected}
      wrap={wrap}
      tone={tone}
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

function chipPad(pressable: boolean, wrap: boolean): string {
  if (wrap) {
    return pressable ? "min-h-[26px] py-[3px] px-2.5" : "min-h-(--status-h) py-[3px] px-[7px]";
  }
  return pressable ? "h-[26px] px-2.5" : "h-(--status-h) px-1.5";
}

function chipIcon(icon: IconName | undefined, tone: ChipTone): IconName | undefined {
  if (icon != null) {
    return icon;
  }
  return tone === "warning" ? "warn" : undefined;
}

function ChipBody(props: {
  readonly label: string;
  readonly value?: string;
  readonly icon?: IconName;
  readonly mono?: boolean;
  readonly selected: boolean;
  readonly wrap: boolean;
  readonly tone: ChipTone;
}) {
  const textClass = chipTextClass(props);
  const iconColor = chipIconColor(props.selected, props.tone);
  return (
    <View
      class={[
        "flex-row gap-1",
        props.wrap ? "items-start min-w-0 w-full" : "items-center",
      ].join(" ")}
    >
      <If when={props.icon}>
        {(name) => (
          <Icon name={name()} size={12} color={iconColor} decorative />
        )}
      </If>
      <If
        when={props.value != null && props.value !== ""}
        else={
          <Text class={props.wrap ? `${textClass} flex-1 min-w-0` : textClass}>
            {props.label}
          </Text>
        }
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

function chipTextClass(props: {
  readonly mono?: boolean;
  readonly selected: boolean;
  readonly tone: ChipTone;
}): string {
  if (props.mono) {
    return "font-mono text-[11px] text-muted-foreground";
  }
  if (props.selected) {
    return "text-[11px] text-accent";
  }
  if (props.tone === "warning") {
    return "text-[11px] leading-[14px] text-s-wait";
  }
  return "text-[11px] text-muted-foreground";
}

function chipIconColor(selected: boolean, tone: ChipTone): IconColorToken {
  if (selected) {
    return "accent";
  }
  if (tone === "warning") {
    return "s-wait";
  }
  return "muted-foreground";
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

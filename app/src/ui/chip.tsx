import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { Icon, type IconColorToken, type IconName } from "./icons";
import { textTooltip } from "./text-tooltip";

export type ChipTone = "default" | "warning" | "fail";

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
  /** Cut a long label with an ellipsis instead of overflowing. */
  readonly truncate?: boolean;
  /** Warning uses wait tokens; fail uses fail tokens. Default icon unless `icon` is set. */
  readonly tone?: ChipTone;
};

/**
 * Compact label chip (design `.chip`): optional icon, optional mono label,
 * optional emphasized value and tooltip. Pressable when `onPress` is set.
 * `wrap` lets a long warning label grow to several lines.
 * `truncate` cuts a long label with an ellipsis.
 */
export function Chip(props: ChipProps) {
  // Every prop is read on each use: a chip outlives many of its states.
  const selected = () => props.selected === true;
  const wrap = () => props.wrap === true;
  const truncate = () => props.truncate === true && !wrap();
  const tone = (): ChipTone => props.tone ?? "default";
  const look = () =>
    [
      "flex-row gap-1 rounded-(--radius-sm)",
      chipWidth(wrap(), truncate()),
      selected() ? "bg-accent-soft" : "bg-surface-3",
      chipPad(props.onPress != null, wrap()),
      props.class ?? "",
    ].join(" ");
  const body = () => (
    <ChipBody
      label={props.label}
      value={props.value}
      icon={chipIcon(props.icon, tone())}
      mono={props.mono}
      selected={selected()}
      wrap={wrap()}
      truncate={truncate()}
      tone={tone()}
    />
  );
  return (
    <If
      when={props.onPress != null}
      else={
        <View
          testID={props.testID}
          accessibilityLabel={chipAccessibilityLabel(props)}
          tooltip={textTooltip(props.tooltip)}
          class={look()}
        >
          {body()}
        </View>
      }
    >
      <Button
        testID={props.testID}
        accessibilityLabel={chipAccessibilityLabel(props)}
        selected={selected()}
        onPress={() => props.onPress?.()}
        tooltip={textTooltip(props.tooltip)}
        class={`${look()} hover:bg-surface-2`}
      >
        {body()}
      </Button>
    </If>
  );
}

function chipWidth(wrap: boolean, truncate: boolean): string {
  if (wrap) {
    return "items-start w-full max-w-full min-w-0";
  }
  if (truncate) {
    return "items-center self-start max-w-full min-w-0 overflow-hidden";
  }
  return "items-center self-start";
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
  if (tone === "warning") {
    return "warn";
  }
  if (tone === "fail") {
    return "x-circle";
  }
  return undefined;
}

function ChipBody(props: {
  readonly label: string;
  readonly value?: string;
  readonly icon?: IconName;
  readonly mono?: boolean;
  readonly selected: boolean;
  readonly wrap: boolean;
  readonly truncate: boolean;
  readonly tone: ChipTone;
}) {
  const textClass = () => chipTextClass(props);
  const iconColor = () => chipIconColor(props.selected, props.tone);
  const clip = () => props.wrap || props.truncate;
  return (
    <View
      class={[
        "flex-row gap-1",
        clip() ? "items-start min-w-0 w-full" : "items-center",
        props.truncate ? "items-center overflow-hidden" : "",
      ].join(" ")}
    >
      {/* Keyed by glyph and color so a change redraws the Canvas glyph. */}
      <Each of={props.icon == null ? [] : [`${props.icon}:${iconColor()}`]} key={(glyph) => glyph}>
        {() => <Icon name={props.icon!} size={12} color={iconColor()} decorative />}
      </Each>
      <If
        when={props.value != null && props.value !== ""}
        else={
          <Text
            class={
              props.truncate
                ? `${textClass()} flex-1 min-w-0 truncate`
                : clip()
                  ? `${textClass()} flex-1 min-w-0`
                  : textClass()
            }
          >
            {props.label}
          </Text>
        }
      >
        <Text class={textClass()}>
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
  if (props.tone === "fail") {
    return "text-[11px] leading-[14px] text-s-fail";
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
  if (tone === "fail") {
    return "s-fail";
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

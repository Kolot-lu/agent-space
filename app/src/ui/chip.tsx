import { Text, View } from "nsh";
import { Icon, type IconName } from "./icons";

export type ChipProps = {
  readonly label: string;
  readonly icon?: IconName;
  readonly mono?: boolean;
  readonly testID?: string;
  readonly class?: string;
  readonly accessibilityLabel?: string;
};

/**
 * Compact label chip (design `.chip`): optional icon, optional mono label.
 */
export function Chip(props: ChipProps) {
  const textClass = props.mono
    ? "font-mono text-[11px] text-muted-foreground"
    : "text-[11px] text-muted-foreground";
  return (
    <View
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel ?? props.label}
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
      <Text class={textClass}>{props.label}</Text>
    </View>
  );
}

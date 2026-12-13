import { Text, View } from "nsh";
import { Icon } from "./icons";
import { statusToken, type StatusKind } from "./tokens";

export type BadgeProps = {
  readonly status: StatusKind;
  /** Override the default status label. */
  readonly label?: string;
  readonly testID?: string;
  readonly class?: string;
};

/**
 * Status pill: always icon + label + status color from tokens.
 */
export function Badge(props: BadgeProps) {
  const token = statusToken(props.status);
  const label = props.label ?? token.label;
  return (
    <View
      testID={props.testID}
      accessibilityLabel={`${label}`}
      class={[
        "flex-row items-center gap-1 self-start rounded-(--radius-pill)",
        "h-(--status-h) pl-1.5 pr-2",
        token.className,
        props.class ?? "",
      ].join(" ")}
    >
      <Icon
        name={token.icon}
        size={12}
        color={token.colorToken}
        class={`text-${token.colorToken}`}
        decorative
        testID={props.testID != null ? `${props.testID}-icon` : "status-icon"}
      />
      <Text class="text-[11.5px] font-medium">{label}</Text>
    </View>
  );
}

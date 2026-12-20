import { Text, View } from "nsh";
import { Icon } from "./icons";
import { statusToken, type StatusKind } from "./tokens";

export type StatusPillProps = {
  readonly kind: StatusKind;
  readonly label: string;
  readonly testID?: string;
  readonly class?: string;
};

/**
 * Status pill (design `.st`): icon + label + status color, never color alone.
 */
export function StatusPill(props: StatusPillProps) {
  const token = () => statusToken(props.kind);
  return (
    <View
      testID={props.testID}
      accessibilityLabel={props.label}
      class={[
        "flex-row items-center gap-1 self-start rounded-(--radius-pill)",
        "h-(--status-h) pl-1.5 pr-2",
        token().className,
        props.class ?? "",
      ].join(" ")}
    >
      <Icon
        name={token().icon}
        size={12}
        color={token().colorToken}
        decorative
        testID={props.testID != null ? `${props.testID}-icon` : "status-pill-icon"}
      />
      <Text class="text-[11.5px] font-medium">{props.label}</Text>
    </View>
  );
}

import { Text, View } from "nsh";
import { Icon, type IconColorToken, type IconName } from "./icons";

export type ExitPillKind = "success" | "failed" | "killed" | "cancelled";

export type ExitPillProps = {
  readonly kind: ExitPillKind;
  readonly label: string;
  readonly testID?: string;
  readonly class?: string;
};

const KIND_CLASS: Record<ExitPillKind, string> = {
  success: "text-s-done bg-s-done-bg",
  failed: "text-s-fail bg-s-fail-bg",
  killed: "text-s-fail bg-s-fail-bg",
  cancelled: "text-muted-foreground bg-muted",
};

const KIND_ICON: Record<ExitPillKind, IconName> = {
  success: "check-circle",
  failed: "x-circle",
  killed: "kill",
  cancelled: "x",
};

const KIND_COLOR: Record<ExitPillKind, IconColorToken> = {
  success: "s-done",
  failed: "s-fail",
  killed: "s-fail",
  cancelled: "muted-foreground",
};

/**
 * Finished-command result pill (Success · 0 / Failed · 101 / Killed).
 */
export function ExitPill(props: ExitPillProps) {
  return (
    <View
      testID={props.testID}
      accessibilityLabel={props.label}
      class={[
        "flex-row items-center gap-1 self-start rounded-(--radius-pill)",
        "h-(--status-h) pl-1.5 pr-2",
        KIND_CLASS[props.kind],
        props.class ?? "",
      ].join(" ")}
    >
      <Icon
        name={KIND_ICON[props.kind]}
        size={12}
        color={KIND_COLOR[props.kind]}
        decorative
        testID={props.testID != null ? `${props.testID}-icon` : "exit-pill-icon"}
      />
      <Text class="text-[11.5px] font-medium">{props.label}</Text>
    </View>
  );
}

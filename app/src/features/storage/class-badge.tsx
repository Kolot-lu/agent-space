import { Text, View } from "nsh";
import type { StorageClass } from "../../generated";
import { Icon } from "../../ui";
import { classBadgeLabel, classIcon, classTone } from "./format";

const TONE_CLASS = {
  free: "border-s-done bg-s-done-bg",
  auto: "border-accent bg-accent-soft",
  keep: "border-line-2 bg-surface-2",
} as const;

const TONE_TEXT = {
  free: "text-s-done",
  auto: "text-accent",
  keep: "text-fg-2",
} as const;

const TONE_ICON = {
  free: "s-done",
  auto: "accent",
  keep: "fg-2",
} as const;

export type ClassBadgeProps = {
  readonly value: StorageClass;
  readonly nowMs: number;
  readonly testID?: string;
};

/**
 * Cleanup class pill: Free · Auto-remove · Keep.
 */
export function ClassBadge(props: ClassBadgeProps) {
  const tone = () => classTone(props.value);
  const label = () => classBadgeLabel(props.value, props.nowMs);
  return (
    <View
      testID={props.testID}
      accessibilityLabel={label()}
      class={[
        "flex-row items-center gap-1 self-start max-w-full min-h-5 px-1.5 py-0.5 rounded-[10px] border",
        TONE_CLASS[tone()],
      ].join(" ")}
    >
      <Icon name={classIcon(props.value)} size={12} color={TONE_ICON[tone()]} decorative />
      <Text
        class={["text-[11.5px] font-medium", TONE_TEXT[tone()]].join(" ")}
        style={{ numberOfLines: 2 }}
      >
        {label()}
      </Text>
    </View>
  );
}

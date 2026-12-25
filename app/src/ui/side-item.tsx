import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import { Icon, type IconName } from "./icons";

/** Trailing count style: neutral pill, attention pill, or faint text hint. */
export type SideItemCountTone = "neutral" | "attention" | "hint";

export type SideItemProps = {
  readonly icon: IconName;
  readonly label: string;
  readonly selected?: boolean;
  /** Trailing count or short hint; hidden when null or empty. */
  readonly count?: string | null;
  readonly countTone?: SideItemCountTone;
  readonly accessibilityLabel?: string;
  readonly testID?: string;
  readonly class?: string;
  readonly onPress?: () => void;
};

const COUNT_CLASS: Record<SideItemCountTone, string> = {
  neutral:
    "min-w-[18px] h-4 px-[5px] rounded-(--radius-pill) bg-surface-3 text-[10.5px] font-bold text-fg-2 text-center leading-4",
  attention:
    "min-w-[18px] h-4 px-[5px] rounded-(--radius-pill) bg-s-wait text-[10.5px] font-bold text-badge-fg text-center leading-4",
  hint: "text-[11.5px] text-fg-3 tabular-nums",
};

/**
 * One 28 px sidebar row: icon, label and an optional trailing count (design `side-item`).
 */
export function SideItem(props: SideItemProps) {
  const hasCount = (): boolean => props.count != null && props.count !== "";
  return (
    <NshButton
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel ?? props.label}
      selected={props.selected === true}
      onPress={props.onPress}
      class={[
        "flex-row items-center gap-2 h-7 px-2 rounded-(--radius) min-w-0",
        "hover:bg-surface-3 active:bg-surface-2 selected:bg-accent-soft",
        props.class ?? "",
      ].join(" ")}
    >
      <Icon
        name={props.icon}
        size={14}
        color={props.selected === true ? "accent" : "fg-2"}
        decorative
      />
      <Text
        class={[
          "flex-1 min-w-0 text-[13px] truncate",
          props.selected === true ? "text-accent font-medium" : "text-sidebar-foreground",
        ].join(" ")}
      >
        {props.label}
      </Text>
      <If when={hasCount()}>
        <View class="flex-none">
          <Text
            testID={props.testID != null ? `${props.testID}-count` : undefined}
            class={COUNT_CLASS[props.countTone ?? "neutral"]}
          >
            {props.count ?? ""}
          </Text>
        </View>
      </If>
    </NshButton>
  );
}

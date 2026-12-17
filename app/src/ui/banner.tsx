import type { JSX } from "nsh";
import { View } from "nsh";
import { Icon, type IconName } from "./icons";

export type BannerTone = "warn" | "info";

export type BannerProps = {
  readonly tone?: BannerTone;
  readonly icon?: IconName;
  readonly testID?: string;
  readonly accessibilityLabel?: string;
  readonly children?: JSX.Element;
  readonly actions?: JSX.Element;
  readonly class?: string;
};

const TONE_CLASS: Record<BannerTone, string> = {
  warn: "border-s-wait/40 bg-s-wait-bg",
  info: "border-border bg-surface-2",
};

/**
 * Full-width status strip (design `.banner`): icon, body, optional actions.
 */
export function Banner(props: BannerProps) {
  const tone = props.tone ?? "warn";
  const icon = props.icon ?? "warn";
  const iconColor = tone === "warn" ? "s-wait" : "fg-2";
  return (
    <View
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel}
      class={[
        "flex-row items-center gap-2.5 px-4 py-2.5 border-b flex-wrap",
        TONE_CLASS[tone],
        props.class ?? "",
      ].join(" ")}
    >
      <Icon name={icon} size={16} color={iconColor} decorative />
      <View class="flex-1 min-w-[240px]">{props.children}</View>
      <If when={props.actions != null}>
        <View class="flex-row items-center gap-1.5 flex-wrap">
          {props.actions}
        </View>
      </If>
    </View>
  );
}

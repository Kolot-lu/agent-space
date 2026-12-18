import type { JSX } from "nsh";
import { View } from "nsh";
import { Icon, type IconColorToken, type IconName } from "./icons";

export type BannerTone = "warn" | "info" | "fail" | "success";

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
  fail: "border-s-fail/40 bg-s-fail-bg",
  success: "border-s-done/40 bg-s-done-bg",
};

const TONE_ICON: Record<BannerTone, IconName> = {
  warn: "warn",
  info: "activity",
  fail: "x-circle",
  success: "check-circle",
};

const TONE_ICON_COLOR: Record<BannerTone, IconColorToken> = {
  warn: "s-wait",
  info: "fg-2",
  fail: "s-fail",
  success: "s-done",
};

/**
 * Full-width status strip (design `.banner`): icon, body, optional actions.
 */
export function Banner(props: BannerProps) {
  const tone = props.tone ?? "warn";
  const icon = props.icon ?? TONE_ICON[tone];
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

      <Icon name={icon} size={16} color={TONE_ICON_COLOR[tone]} decorative />
      <View class="flex-1 min-w-[240px]">{props.children}</View>
      <If when={props.actions != null}>
        <View class="flex-row items-center gap-1.5 flex-wrap">
          {props.actions}
        </View>
      </If>
    </View>
  );
}

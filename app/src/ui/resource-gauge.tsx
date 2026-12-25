import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import { Icon, type IconColorToken, type IconName } from "./icons";
import { ProgressBar, type ProgressBarTone } from "./progress-bar";

export type ResourceGaugeProps = {
  readonly label: string;
  readonly icon: IconName;
  readonly percent: number;
  /** RAM uses warn ≥ 85 and fail ≥ 95; CPU stays default. */
  readonly warnAt?: number;
  readonly failAt?: number;
  readonly onPress?: () => void;
  readonly testID?: string;
};

/**
 * Compact RAM/CPU gauge: icon, label, 6 px bar, bold percent (design TopBar).
 */
export function ResourceGauge(props: ResourceGaugeProps) {
  // Read through functions: the percent changes while the gauge stays mounted.
  const clamped = () => Math.max(0, Math.min(100, Math.round(props.percent)));
  const tone = () => gaugeTone(clamped(), props.warnAt, props.failAt);
  const body = (
    <View
      testID={props.testID}
      class="flex-row items-center gap-1.5 w-[116px]"
      accessibilityLabel={`${props.label} ${clamped()} percent used`}
    >
      <Icon name={props.icon} size={12} color={gaugeIconColor(tone())} decorative />
      <Text class="text-[12px] leading-[16px] text-fg-3">{props.label}</Text>
      <ProgressBar
        value={clamped()}
        thick
        tone={tone()}
        class="flex-1 min-w-0"
        testID={props.testID != null ? `${props.testID}-bar` : undefined}
      />
      <Text
        testID={props.testID != null ? `${props.testID}-value` : undefined}
        class="text-[12px] leading-[16px] font-semibold text-foreground tabular-nums w-[30px] text-right"
      >
        {`${clamped()}%`}
      </Text>
    </View>
  );
  if (props.onPress == null) {
    return body;
  }
  return (
    <NshButton
      onPress={props.onPress}
      accessibilityLabel={`${props.label} ${clamped()} percent used`}
      testID={props.testID != null ? `${props.testID}-btn` : undefined}
      class="rounded-(--radius-sm) hover:bg-surface-3 active:bg-surface-2"
    >
      {body}
    </NshButton>
  );
}

/** RAM bar tone from design thresholds. */
export function gaugeTone(
  percent: number,
  warnAt: number = 85,
  failAt: number = 95,
): ProgressBarTone {
  if (percent >= failAt) {
    return "fail";
  }
  if (percent >= warnAt) {
    return "warn";
  }
  return "default";
}

function gaugeIconColor(tone: ProgressBarTone): IconColorToken {
  if (tone === "fail") {
    return "s-fail";
  }
  if (tone === "warn") {
    return "s-wait";
  }
  return "fg-2";
}

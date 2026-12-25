import { Progress } from "nsh/base";

export type ProgressBarTone = "ok" | "warn" | "fail" | "default";

export type ProgressBarProps = {
  /** Percent complete, 0–100. */
  readonly value: number;
  readonly testID?: string;
  readonly accessibilityLabel?: string;
  readonly class?: string;
  /** Track height: 4 px default, 6 px for gauges (`t6` in the design). */
  readonly thick?: boolean;
  readonly tone?: ProgressBarTone;
};

const INDICATOR: Record<ProgressBarTone, string> = {
  default: "bg-primary",
  ok: "bg-s-done",
  warn: "bg-s-wait",
  fail: "bg-s-fail",
};

/**
 * Linear progress track (design `.bar`): 4 px default, optional 6 px gauges.
 */
export function ProgressBar(props: ProgressBarProps) {
  // Read through functions: gauges change value while they stay mounted.
  const height = () => (props.thick === true ? "h-1.5" : "h-1");
  const clamped = () => Math.max(0, Math.min(100, props.value));
  return (
    <Progress
      value={clamped()}
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel}
      class={["w-full", props.class ?? ""].join(" ")}
      trackClass={`${height()} w-full overflow-hidden rounded-full bg-surface-3`}
      indicatorClass={`${height()} rounded-full ${INDICATOR[props.tone ?? "default"]}`}
    />
  );
}

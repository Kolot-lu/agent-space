import { View } from "nsh";

export type SegmentedBarTone = "free" | "auto" | "keep";

export type SegmentedBarSegment = {
  readonly value: number;
  readonly tone: SegmentedBarTone;
};

export type SegmentedBarProps = {
  readonly segments: readonly SegmentedBarSegment[];
  readonly testID?: string;
  readonly accessibilityLabel?: string;
  readonly class?: string;
};

const TONE_CLASS: Record<SegmentedBarTone, string> = {
  free: "bg-s-done",
  auto: "bg-accent",
  keep: "bg-fg-3",
};

/**
 * Horizontal Free / Auto-remove / Keep bar (design `.sbar`).
 */
export function SegmentedBar(props: SegmentedBarProps) {
  const total = props.segments.reduce((sum, segment) => sum + segment.value, 0);
  return (
    <View
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel}
      class={[
        "flex-row h-2.5 w-full overflow-hidden rounded-[5px] bg-surface-3 gap-0.5",
        props.class ?? "",
      ].join(" ")}
    >
      <Each of={[...props.segments]} key={(segment: SegmentedBarSegment) => segment.tone}>
        {(segment) => (
          <If when={segment().value > 0 && total > 0}>
            <View
              class={["h-full", TONE_CLASS[segment().tone]].join(" ")}
              style={{ width: `${percentOf(segment().value, total)}%` }}
            />
          </If>
        )}
      </Each>
    </View>
  );
}

function percentOf(value: number, total: number): number {
  return Math.max(value > 0 ? 1.5 : 0, Math.round((value / total) * 1000) / 10);
}

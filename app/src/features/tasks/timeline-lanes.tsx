import { Text, View, signal } from "nsh";
import { Button as NshButton } from "nsh/base";
import type { TimelineEntry, TimelineLane } from "../../generated";
import {
  LANE_BAR_CLASS,
  LANE_LABELS,
  TIMELINE_LANES,
  barAccessibilityLabel,
  barWidthPercent,
  rulerTickLabels,
  timeToPercent,
} from "./timeline-helpers";

export type TimelineLanesProps = {
  readonly entries: readonly TimelineEntry[];
  readonly from: number;
  readonly to: number;
  readonly playhead: number;
  readonly selectedIndex: number | null;
  readonly onSelect: (index: number) => void;
};

/**
 * Time ruler and one track per lane, with a playhead.
 */
export function TimelineLanes(props: TimelineLanesProps) {
  const trackWidth = signal(280);
  const ticks = () => rulerTickLabels(props.from, props.to);
  const playheadPct = () => timeToPercent(props.playhead, props.from, props.to);
  return (
    <View testID="timeline-lanes" class="flex-col gap-1">
      <View class="flex-row items-center">
        <View class="w-[74px] flex-none" />
        <View class="flex-1 flex-row justify-between">
          <Each of={ticks()} key={(label: string, i: number) => `${i}-${label}`}>
            {(label) => (
              <Text class="font-mono text-[11px] leading-[14px] text-fg-3 tabular-nums">
                {label()}
              </Text>
            )}
          </Each>
        </View>
      </View>
      <Each of={[...TIMELINE_LANES]} key={(lane: TimelineLane) => lane}>
        {(lane) => (
          <LaneRow
            lane={lane()}
            entries={props.entries}
            from={props.from}
            to={props.to}
            playheadPct={playheadPct()}
            selectedIndex={props.selectedIndex}
            trackWidth={trackWidth()}
            onTrackWidth={(width) => trackWidth.set(width)}
            onSelect={props.onSelect}
          />
        )}
      </Each>
    </View>
  );
}

function LaneRow(props: {
  readonly lane: TimelineLane;
  readonly entries: readonly TimelineEntry[];
  readonly from: number;
  readonly to: number;
  readonly playheadPct: number;
  readonly selectedIndex: number | null;
  readonly trackWidth: number;
  readonly onTrackWidth: (width: number) => void;
  readonly onSelect: (index: number) => void;
}) {
  const indexed = () =>
    props.entries
      .map((entry, index) => ({ entry, index }))
      .filter((item) => item.entry.lane === props.lane);
  return (
    <View
      testID={`timeline-lane-${props.lane}`}
      class="flex-row items-center"
    >
      <Text class="w-[74px] flex-none text-[12px] leading-[16px] text-muted-foreground">
        {LANE_LABELS[props.lane]}
      </Text>
      <View
        class="relative flex-1 h-5 rounded-(--radius-sm) bg-surface-2"
        onLayout={(event) => {
          if (event.bounds.size.width > 0) {
            props.onTrackWidth(event.bounds.size.width);
          }
        }}
      >
        <Each
          of={indexed()}
          key={(item: { entry: TimelineEntry; index: number }) =>
            String(item.index)
          }
        >
          {(item) => (
            <TimelineBar
              entry={item().entry}
              index={item().index}
              from={props.from}
              to={props.to}
              trackWidth={props.trackWidth}
              selected={props.selectedIndex === item().index}
              onSelect={props.onSelect}
            />
          )}
        </Each>
        <View
          class="absolute top-[-3px] bottom-[-3px] w-0.5 bg-foreground"
          style={{ left: `${props.playheadPct}%` }}
          accessibilityElementsHidden
        />
      </View>
    </View>
  );
}

function TimelineBar(props: {
  readonly entry: TimelineEntry;
  readonly index: number;
  readonly from: number;
  readonly to: number;
  readonly trackWidth: number;
  readonly selected: boolean;
  readonly onSelect: (index: number) => void;
}) {
  const left = () => timeToPercent(props.entry.at, props.from, props.to);
  const width = () =>
    barWidthPercent({
      at: props.entry.at,
      until: props.entry.until,
      from: props.from,
      to: props.to,
      trackWidthPx: props.trackWidth,
    });
  return (
    <NshButton
      testID={`timeline-bar-${props.index}`}
      accessibilityLabel={barAccessibilityLabel(props.entry)}
      selected={props.selected}
      onPress={() => props.onSelect(props.index)}
      class={[
        "absolute top-[3px] h-3.5 rounded-(--radius-kbd) hover:brightness-110 active:brightness-90 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring",
        LANE_BAR_CLASS[props.entry.lane],
        props.selected ? "outline-2 outline-foreground" : "",
      ].join(" ")}
      style={{
        left: `${left()}%`,
        width: `${width()}%`,
        minWidth: 4,
      }}
    />
  );
}

import { Scroll, Text, View } from "nsh";
import type {
  Agent,
  FileChange,
  QuestionDto,
  TaskTimeline,
  TimelineEntry,
} from "../../generated";
import { Button, EmptyState, LoadingIndicator } from "../../ui";
import { TimelineLanes } from "./timeline-lanes";
import {
  TimelineReplay,
  type TimelineReplayProps,
} from "./timeline-replay";
import { TimelineSelection } from "./timeline-selection";

export type TaskDetailTimelineProps = {
  readonly loading: boolean;
  readonly error: string | null;
  readonly timeline: TaskTimeline | null;
  readonly replay: Omit<TimelineReplayProps, "from" | "to">;
  readonly selectedIndex: number | null;
  readonly selectedQuestion?: QuestionDto | null;
  readonly agents?: readonly Agent[];
  readonly canOpenAgent: boolean;
  readonly diffFiles: readonly FileChange[] | null;
  readonly diffLoading: boolean;
  readonly onRetry: () => void;
  readonly onSelect: (index: number) => void;
  readonly onOpenAgent: () => void;
  readonly onShowDiff: () => void;
};

const EMPTY =
  "No activity yet — the timeline fills once the task starts";
const TRUNCATED = "Showing the first 5000 events";

/**
 * Timeline tab: loading, error, empty, lanes, replay and selection.
 */
export function TaskDetailTimeline(props: TaskDetailTimelineProps) {
  return (
    <Scroll
      testID="task-detail-timeline"
      class="flex-1 min-h-0"
      contentClass="gap-3.5 pb-4"
    >
      <If when={props.loading}>
        <LoadingIndicator
          label="Loading timeline"
          testID="timeline-loading"
        />
      </If>
      <If when={props.error != null && !props.loading}>
        <View testID="timeline-error" class="gap-2">
          <Text class="text-[13px] text-destructive">{props.error}</Text>
          <Button
            testID="timeline-retry"
            label="Retry"
            size="sm"
            onPress={props.onRetry}
            class="self-start"
          />
        </View>
      </If>
      <If
        when={
          !props.loading &&
          props.error == null &&
          props.timeline != null &&
          isEmpty(props.timeline)
        }
      >
        <EmptyState testID="timeline-empty" title={EMPTY} />
      </If>
      <If
        when={
          !props.loading &&
          props.error == null &&
          props.timeline != null &&
          !isEmpty(props.timeline)
        }
      >
        <TimelineBody {...props} timeline={props.timeline as TaskTimeline} />
      </If>
    </Scroll>
  );
}

function TimelineBody(
  props: TaskDetailTimelineProps & { readonly timeline: TaskTimeline },
) {
  const from = props.timeline.from ?? 0;
  const to = props.timeline.to ?? from;
  const selected = (): TimelineEntry | null => {
    const index = props.selectedIndex;
    if (index == null) {
      return null;
    }
    return props.timeline.entries[index] ?? null;
  };
  return (
    <View class="gap-3.5">
      <If when={props.timeline.truncated}>
        <Text
          testID="timeline-truncated"
          class="text-[12px] leading-[16px] text-muted-foreground"
        >
          {TRUNCATED}
        </Text>
      </If>
      <TimelineReplay
        playing={props.replay.playing}
        playhead={props.replay.playhead}
        from={from}
        to={to}
        speed={props.replay.speed}
        onTogglePlay={props.replay.onTogglePlay}
        onScrub={props.replay.onScrub}
        onSpeed={props.replay.onSpeed}
        onSliderFocus={props.replay.onSliderFocus}
      />
      <TimelineLanes
        entries={props.timeline.entries}
        from={from}
        to={to}
        playhead={props.replay.playhead}
        selectedIndex={props.selectedIndex}
        onSelect={props.onSelect}
      />
      <If when={selected() != null}>
        <TimelineSelection
          entry={selected() as TimelineEntry}
          canOpenAgent={props.canOpenAgent}
          diffFiles={props.diffFiles}
          diffLoading={props.diffLoading}
          question={props.selectedQuestion}
          agents={props.agents}
          onOpenAgent={props.onOpenAgent}
          onShowDiff={props.onShowDiff}
        />
      </If>
    </View>
  );
}

function isEmpty(timeline: TaskTimeline): boolean {
  return (
    timeline.entries.length === 0 ||
    timeline.from == null ||
    timeline.to == null
  );
}

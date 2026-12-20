import { Text, View } from "nsh";
import type { Agent, FileChange, QuestionDto, TimelineEntry } from "../../generated";
import { Button, Panel } from "../../ui";
import { formatClockHm } from "../../ui";
import { QuestionBubble } from "../questions";
import { FileChangesPanel } from "./file-changes-panel";
import { LANE_LABELS } from "./timeline-helpers";

export type TimelineSelectionProps = {
  readonly entry: TimelineEntry;
  readonly canOpenAgent: boolean;
  readonly diffFiles: readonly FileChange[] | null;
  readonly diffLoading: boolean;
  readonly question?: QuestionDto | null;
  readonly agents?: readonly Agent[];
  readonly onOpenAgent: () => void;
  readonly onShowDiff: () => void;
};

/**
 * Selected entry: time, lane, title, and the action for its target.
 */
export function TimelineSelection(props: TimelineSelectionProps) {
  return (
    <Panel testID="timeline-selection" class="px-3 py-2.5 gap-1.5">
      <View class="flex-row items-center gap-2">
        <Text
          testID="timeline-selection-time"
          class="flex-1 text-[11px] leading-[14px] font-semibold text-muted-foreground"
        >
          {`In stream · ${formatClockHm(props.entry.at)}`}
        </Text>
        <If
          when={
            props.entry.target.kind === "agent_event" && props.canOpenAgent
          }
        >
          <Button
            testID="timeline-open-agent"
            label="Open in agent view"
            variant="link"
            size="sm"
            onPress={props.onOpenAgent}
          />
        </If>
        <If when={props.entry.target.kind === "checkpoint"}>
          <Button
            testID="timeline-show-diff"
            label="Show diff"
            variant="link"
            size="sm"
            busy={props.diffLoading}
            onPress={props.onShowDiff}
          />
        </If>
      </View>
      <If when={props.question}>
        {(question) => (
          <QuestionBubble question={question()} agents={props.agents} />
        )}
      </If>
      <If when={props.question == null}>
        <Text
          testID="timeline-selection-title"
          class="text-[13px] leading-[18px] text-foreground"
        >
          {`${LANE_LABELS[props.entry.lane]} · ${props.entry.title}`}
        </Text>
      </If>
      <If when={props.diffLoading}>
        <Text
          testID="timeline-diff-loading"
          class="text-[12px] text-muted-foreground"
        >
          Loading diff
        </Text>
      </If>
      <If when={props.diffFiles != null && !props.diffLoading}>
        <FileChangesPanel
          files={props.diffFiles ?? []}
          testID="timeline-checkpoint-files"
          emptyText="No changes"
        />
      </If>
    </Panel>
  );
}

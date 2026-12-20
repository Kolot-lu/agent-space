import { Text, View, signal } from "nsh";
import { Button as NshButton } from "nsh/base";
import type { ReportDto, TaskId } from "../../../generated";
import {
  Button,
  Chip,
  Icon,
  Panel,
  StatusPill,
  formatClockHm,
} from "../../../ui";
import { outcomeBadge, previewChangedFiles } from "./feed-helpers";

export type ReportCardProps = {
  readonly report: ReportDto;
  readonly taskTitle: string;
  readonly agentName: string;
  readonly onOpenTask?: (taskId: TaskId) => void;
};

/**
 * Work-report card: outcome, summary, files, learnings, blockers, Open task.
 */
export function ReportCard(props: ReportCardProps) {
  const summaryOpen = signal(false);
  const learningsOpen = signal(false);
  const badge = () => outcomeBadge(props.report.outcome);
  const files = () => previewChangedFiles(props.report.files_changed);
  const blockers = () => props.report.blockers?.trim() ?? "";

  return (
    <Panel
      testID={`feed-report-${props.report.id}`}
      class="my-1 overflow-hidden"
    >
      <View class="flex-row items-center gap-2 px-3 py-2.5">
        <Text class="text-[13px] leading-[18px] font-semibold text-foreground flex-1 min-w-0 truncate">
          {`Report · ${props.taskTitle}`}
        </Text>
        <If when={props.agentName !== ""}>
          <Chip label={props.agentName} />
        </If>
        <StatusPill
          testID={`feed-report-outcome-${props.report.id}`}
          kind={badge().kind}
          label={badge().label}
        />
        <Text class="font-mono text-[12px] leading-[16px] text-muted-foreground">
          {formatClockHm(props.report.created_at)}
        </Text>
      </View>
      <View class="px-3 pb-3 gap-2.5">
        <NshButton
          testID={`feed-report-summary-${props.report.id}`}
          accessibilityLabel="Toggle report summary"
          onPress={() => summaryOpen.update((open) => !open)}
          class="w-full"
        >
          <Text
            class="text-[13px] leading-[18px] text-foreground"
            style={summaryOpen() ? undefined : { numberOfLines: 3 }}
          >
            {props.report.summary}
          </Text>
        </NshButton>
        <View class="gap-1">
          <Text class="text-[11px] leading-[14px] font-semibold text-fg-3">
            Files changed
          </Text>
          <Text class="text-[13px] leading-[18px] text-foreground tabular-nums">
            {`${props.report.files_changed.length} files`}
          </Text>
          <Each of={files().shown} key={(path) => path}>
            {(path) => (
              <Text class="font-mono text-[12px] leading-[16px] text-muted-foreground">
                {path()}
              </Text>
            )}
          </Each>
          <If when={files().more > 0}>
            <Text class="text-[12px] leading-[16px] text-fg-3">
              {`+${files().more} more`}
            </Text>
          </If>
        </View>
        <If when={props.report.learnings.length > 0}>
          <NshButton
            testID={`feed-report-learnings-${props.report.id}`}
            accessibilityLabel="Toggle learnings"
            onPress={() => learningsOpen.update((open) => !open)}
            class="flex-row items-center gap-1 self-start"
          >
            <Icon
              name={learningsOpen() ? "chev-down" : "chev-right"}
              size={12}
              color="fg-3"
              decorative
            />
            <Text class="text-[12px] leading-[16px] text-muted-foreground">
              Learnings
            </Text>
          </NshButton>
          <If when={learningsOpen()}>
            <Each of={props.report.learnings} key={(line) => line}>
              {(line) => (
                <Text class="text-[13px] leading-[18px] text-foreground">
                  {line()}
                </Text>
              )}
            </Each>
          </If>
        </If>
        <View class="gap-0.5">
          <Text class="text-[11px] leading-[14px] font-semibold text-fg-3">
            Blockers
          </Text>
          <Text class="text-[13px] leading-[18px] text-foreground">
            {blockers() !== "" ? blockers() : "None"}
          </Text>
        </View>
        <If when={props.report.task != null && props.onOpenTask != null}>
          <Button
            label="Open task"
            size="sm"
            testID={`feed-report-open-${props.report.id}`}
            onPress={() => {
              const taskId = props.report.task;
              if (taskId != null) {
                props.onOpenTask?.(taskId);
              }
            }}
          />
        </If>
      </View>
    </Panel>
  );
}

import { Scroll, Text } from "nsh";

export type TaskDetailReportProps = {
  readonly summary?: string;
  readonly role: string;
};

/**
 * Report tab: completion summary or empty copy.
 */
export function TaskDetailReport(props: TaskDetailReportProps) {
  const hasReport =
    props.summary != null && props.summary.trim() !== "";
  return (
    <Scroll
      testID="task-detail-report"
      class="flex-1 min-h-0"
      contentClass="gap-3.5"
    >
      <If when={hasReport}>
        <Text class="text-[13px] leading-[18px] text-foreground">
          {props.summary}
        </Text>
      </If>
      <If when={!hasReport}>
        <Text
          testID="task-detail-report-empty"
          class="text-[13px] leading-[18px] text-muted-foreground"
        >
          {`No report yet. ${props.role} reports to the coordinator when the task is done.`}
        </Text>
      </If>
    </Scroll>
  );
}

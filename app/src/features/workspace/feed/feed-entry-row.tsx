import { View } from "nsh";
import type { Agent, ReportDto, Task, TaskId } from "../../../generated";
import { FeedQuestionLine } from "./feed-question-line";
import { FeedStatusLine } from "./feed-status-line";
import {
  agentNameOf,
  autonomyLineText,
  lookupReport,
  taskTitleOf,
  type StreamRow,
} from "./feed-helpers";
import { ReportCard } from "./report-card";

type FeedRowModel = Extract<StreamRow, { source: "feed" }>;

export type FeedEntryRowProps = {
  readonly row: () => FeedRowModel;
  readonly reports: () => readonly ReportDto[];
  readonly agents: () => readonly Agent[];
  readonly tasks: () => readonly Task[] | null | undefined;
  readonly onOpenTask?: (taskId: TaskId) => void;
  readonly onOpenQuestion?: (questionId: string) => void;
};

/**
 * One feed row: report card when the report is loaded, otherwise a status line.
 */
export function FeedEntryRow(props: FeedEntryRowProps) {
  const entry = () => props.row().entry;
  const report = () => {
    const kind = entry().kind;
    if (kind.kind !== "report") {
      return undefined;
    }
    return lookupReport(props.reports(), kind.report);
  };
  return (
    <View>
      <If when={entry().kind.kind === "report" && report() != null}>
        <ReportCard
          report={report()!}
          taskTitle={taskTitleOf(props.tasks(), report()?.task)}
          agentName={agentNameOf(props.agents(), report()?.agent)}
          onOpenTask={props.onOpenTask}
        />
      </If>
      <If when={entry().kind.kind === "question"}>
        <FeedQuestionLine
          testID={`feed-line-${entry().id}`}
          at={entry().at}
          text={entry().text}
          onOpen={() => {
            const kind = entry().kind;
            if (kind.kind === "question") {
              props.onOpenQuestion?.(kind.question);
            }
          }}
        />
      </If>
      <If
        when={
          entry().kind.kind !== "question" &&
          (entry().kind.kind !== "report" || report() == null)
        }
      >
        <FeedStatusLine
          testID={`feed-line-${entry().id}`}
          at={entry().at}
          author={
            entry().kind.kind === "status"
              ? agentNameOf(props.agents(), entry().author)
              : undefined
          }
          text={
            entry().kind.kind === "autonomy"
              ? autonomyLineText(entry())
              : entry().text
          }
          system={entry().kind.kind === "autonomy"}
        />
      </If>
    </View>
  );
}

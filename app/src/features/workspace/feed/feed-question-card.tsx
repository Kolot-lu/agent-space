import { Text, View } from "nsh";
import type { DaemonClient } from "../../../api";
import type { Agent, QuestionDto, Task } from "../../../generated";
import { Chip, Panel, StatusPill, formatClockHm } from "../../../ui";
import { QuestionAnswerBox } from "../../questions";
import { agentNameOf, taskTitleOf } from "./feed-helpers";

export type FeedQuestionCardProps = {
  readonly question: QuestionDto;
  readonly client: DaemonClient;
  readonly agents: readonly Agent[];
  readonly tasks?: readonly Task[] | null;
  readonly highlighted?: boolean;
};

/**
 * Escalated question at the top of the Feed, with an inline answer box.
 */
export function FeedQuestionCard(props: FeedQuestionCardProps) {
  const asker = () => agentNameOf(props.agents, props.question.asker);
  const taskTitle = () =>
    props.question.task == null
      ? ""
      : taskTitleOf(props.tasks, props.question.task);
  const context = () => props.question.context?.trim() ?? "";
  const note = () => props.question.escalate_note?.trim() ?? "";
  return (
    <View
      testID={`feed-question-${props.question.id}`}
      accessibilityLabel="Question escalated to you"
    >
      <Panel
        class={
          props.highlighted === true
            ? "px-3.5 py-3 gap-2 border-s-wait bg-s-wait-bg"
            : "px-3.5 py-3 gap-2 border-s-wait"
        }
      >
        <View class="flex-row items-center gap-2 flex-wrap">
          <Text class="flex-1 min-w-0 text-[13px] leading-[18px] font-semibold text-foreground">
            {`${asker() === "" ? "Agent" : asker()} asks · escalated by coordinator`}
          </Text>
          <If when={taskTitle() !== "" && taskTitle() !== "task"}>
            <Chip label={taskTitle()} />
          </If>
          <StatusPill kind="waiting" label="Waiting on you" />
          <Text class="font-mono text-[12px] leading-[16px] text-muted-foreground">
            {formatClockHm(props.question.escalated_at ?? props.question.created_at)}
          </Text>
        </View>
        <Text class="text-[14px] leading-[20px] text-foreground">
          {props.question.text}
        </Text>
        <If when={context() !== ""}>
          <Text class="text-[12px] leading-[16px] text-muted-foreground">
            {context()}
          </Text>
        </If>
        <If when={note() !== ""}>
          <Text class="text-[12px] leading-[16px] text-muted-foreground">
            {note()}
          </Text>
        </If>
        <QuestionAnswerBox
          client={props.client}
          questionId={props.question.id}
        />
      </Panel>
    </View>
  );
}

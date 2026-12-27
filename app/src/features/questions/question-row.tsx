import { Text, View } from "nsh";
import type { DaemonClient } from "../../api";
import type { Agent, QuestionDto, Task } from "../../generated";
import { Panel } from "../../ui";
import { QuestionAnswerBox } from "./question-answer-box";
import { waitingSince } from "./user-questions";

export type QuestionRowProps = {
  readonly question: QuestionDto;
  readonly client: DaemonClient;
  readonly agents: readonly Agent[];
  readonly tasks?: readonly Task[] | null;
  readonly nowMs: number;
  readonly highlighted?: boolean;
  readonly onDismiss: () => Promise<unknown>;
};

/** "just now", "5 min", "3 h" or "2 d". */
export function waitedFor(since: number, now: number): string {
  const minutes = Math.floor(Math.max(0, now - since) / 60_000);
  if (minutes < 1) {
    return "just now";
  }
  if (minutes < 60) {
    return `${minutes} min`;
  }
  const hours = Math.floor(minutes / 60);
  return hours < 24 ? `${hours} h` : `${Math.floor(hours / 24)} d`;
}

/** One question in "Needs you": who asks, for which task, how long, and the answer. */
export function QuestionRow(props: QuestionRowProps) {
  const askers = (): string => {
    const waiting = props.question.waiting ?? [];
    const ids = waiting.length > 0 ? waiting : [props.question.asker];
    const names = ids.map((id) => props.agents.find((agent) => agent.id === id)?.name ?? "Agent");
    return `${names.join(", ")} ${names.length > 1 ? "ask" : "asks"}`;
  };
  const taskTitle = (): string =>
    props.tasks?.find((task) => task.id === props.question.task)?.title ?? "";
  const context = () => props.question.context?.trim() ?? "";
  const note = () => props.question.escalate_note?.trim() ?? "";
  return (
    <View testID={`needs-you-question-${props.question.id}`}>
      <Panel testID={props.highlighted === true ? "needs-you-highlighted" : undefined} class={props.highlighted === true ? "p-2 gap-1.5 border-s-wait bg-s-wait-bg" : "p-2 gap-1.5 border-s-wait"}>
        <View class="flex-row items-start gap-2">
          <Text class="flex-1 min-w-0 text-[12px] leading-[16px] font-semibold text-foreground">
            {askers()}
          </Text>
          <Text class="text-[11px] leading-[16px] text-muted-foreground">
            {waitedFor(waitingSince(props.question), props.nowMs)}
          </Text>
        </View>
        <If when={taskTitle() !== ""}>
          <Text class="text-[11px] leading-[14px] text-muted-foreground">{taskTitle()}</Text>
        </If>
        <Text class="text-[13px] leading-[18px] text-foreground">{props.question.text}</Text>
        <If when={context() !== ""}>
          <Text class="text-[12px] leading-[16px] text-muted-foreground">{context()}</Text>
        </If>
        <If when={note() !== ""}>
          <Text class="text-[12px] leading-[16px] text-muted-foreground">{note()}</Text>
        </If>
        <QuestionAnswerBox
          client={props.client}
          questionId={props.question.id}
          options={props.question.options}
          multiple={props.question.multiple}
          onDismiss={props.onDismiss}
        />
      </Panel>
    </View>
  );
}

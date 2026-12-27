import { Text, View, signal } from "nsh";
import { errorMessage, type DaemonClient } from "../../api";
import type { Agent, QuestionDto, Task } from "../../generated";
import { Button, Panel } from "../../ui";
import { QuestionAnswerBox } from "./question-answer-box";
import { waitingSince } from "./user-questions";

export type QuestionRowProps = {
  readonly question: QuestionDto;
  readonly client: DaemonClient;
  readonly agents: readonly Agent[];
  readonly tasks?: readonly Task[] | null;
  readonly nowMs: number;
  readonly highlighted?: boolean;
  /** Withdraws the question; the agent learns that this was not a yes. */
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
    return ids
      .map((id) => props.agents.find((agent) => agent.id === id)?.name ?? "Agent")
      .join(", ");
  };
  const taskTitle = (): string =>
    props.tasks?.find((task) => task.id === props.question.task)?.title ?? "";
  const context = () => props.question.context?.trim() ?? "";
  const note = () => props.question.escalate_note?.trim() ?? "";
  const dismissing = signal(false);
  const dismissError = signal<string | null>(null);
  async function dismiss(): Promise<void> {
    if (dismissing()) {
      return;
    }
    dismissing.set(true);
    dismissError.set(null);
    try {
      await props.onDismiss();
    } catch (err) {
      dismissError.set(errorMessage(err));
    } finally {
      dismissing.set(false);
    }
  }

  return (
    <View testID={`needs-you-question-${props.question.id}`}>
      <Panel class={props.highlighted === true ? "p-2 gap-1.5 border-s-wait bg-s-wait-bg" : "p-2 gap-1.5 border-s-wait"}>
        <View class="flex-row items-start gap-2">
          <Text class="flex-1 min-w-0 text-[12px] leading-[16px] font-semibold text-foreground">
            {`${askers()} asks`}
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
        />
        <Button
          testID="question-dismiss"
          label="Dismiss"
          size="sm"
          variant="ghost"
          class="self-start"
          disabled={dismissing()}
          onPress={() => void dismiss()}
        />
        <If when={dismissError() != null}>
          <Text class="text-[12px] leading-[16px] text-destructive">{dismissError() ?? ""}</Text>
        </If>
      </Panel>
    </View>
  );
}

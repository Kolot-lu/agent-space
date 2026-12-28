import { Text, View, signal } from "nsh";
import { errorMessage } from "../../api";
import type { Agent, QuestionDto, Task } from "../../generated";
import { Button, Panel } from "../../ui";
import { dropDraft } from "./question-draft";
import { askersLine, taskTitleOf, waitedFor } from "./question-labels";
import { waitingSince } from "./user-questions";

export type QuestionCardProps = {
  /** The questions of one call, never empty. */
  readonly questions: readonly QuestionDto[];
  readonly agents: readonly Agent[];
  readonly tasks?: readonly Task[] | null;
  readonly nowMs: number;
  readonly highlighted?: boolean;
  readonly onAnswer: () => void;
  /** Withdraws a question; the agent learns that this was not a yes. */
  readonly onDismiss: (questionId: string) => Promise<unknown>;
};

/** Markdown marks dropped: the card shows only the start, as plain text. */
function plainPreview(markdown: string): string {
  return markdown
    .replace(/^\s*(?:#{1,6}|>|[-*]|\d+\.)\s+/gm, "")
    .replace(/\*\*|`/g, "")
    .replace(/\s*\n\s*/g, " ")
    .trim();
}

/** A short entry in "Needs you": who asks, the start of the question, and Answer. */
export function QuestionCard(props: QuestionCardProps) {
  const first = () => props.questions[0]!;
  const context = () => plainPreview(first().context ?? "");
  const busy = signal(false);
  const error = signal<string | null>(null);

  async function dismiss(): Promise<void> {
    if (busy()) {
      return;
    }
    busy.set(true);
    error.set(null);
    try {
      for (const question of props.questions) {
        await props.onDismiss(question.id);
        dropDraft(question.id);
      }
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      busy.set(false);
    }
  }

  return (
    <View testID={`needs-you-question-${first().id}`}>
      <Panel
        testID={props.highlighted === true ? "needs-you-highlighted" : undefined}
        class={props.highlighted === true ? "p-2 gap-1.5 border-s-wait bg-s-wait-bg" : "p-2 gap-1.5 border-s-wait"}
      >
        <View class="flex-row items-start gap-2">
          <Text class="flex-1 min-w-0 text-[12px] leading-[16px] font-semibold text-foreground">
            {askersLine(first(), props.agents)}
          </Text>
          <Text class="text-[11px] leading-[16px] text-muted-foreground">
            {waitedFor(waitingSince(first()), props.nowMs)}
          </Text>
        </View>
        <If when={taskTitleOf(first(), props.tasks) !== ""}>
          <Text class="text-[11px] leading-[14px] text-muted-foreground" style={{ numberOfLines: 1 }}>
            {taskTitleOf(first(), props.tasks)}
          </Text>
        </If>
        <If when={props.questions.length > 1}>
          <Text class="text-[11px] leading-[14px] font-semibold text-s-wait">
            {`${props.questions.length} questions`}
          </Text>
        </If>
        <Text class="text-[13px] leading-[18px] text-foreground" style={{ numberOfLines: 3 }}>
          {first().text}
        </Text>
        <If when={context() !== ""}>
          <Text class="text-[12px] leading-[16px] text-muted-foreground" style={{ numberOfLines: 2 }}>
            {context()}
          </Text>
        </If>
        <View class="flex-row items-center gap-2">
          <Button
            testID={`needs-you-answer-${first().id}`}
            label="Answer"
            size="sm"
            variant="primary"
            disabled={busy()}
            onPress={props.onAnswer}
          />
          <Button
            testID={`needs-you-dismiss-${first().id}`}
            label="Dismiss"
            size="sm"
            variant="ghost"
            class="ml-auto"
            disabled={busy()}
            onPress={() => void dismiss()}
          />
        </View>
        <If when={error() != null}>
          <Text testID="question-card-error" class="text-[12px] leading-[16px] text-destructive">
            {error()}
          </Text>
        </If>
      </Panel>
    </View>
  );
}

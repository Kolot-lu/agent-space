import { Scroll, Text, View, computed, keymap, signal } from "nsh";
import {
  answerQuestion,
  cancelQuestion,
  errorMessage,
  watchLink,
  type DaemonClient,
} from "../../api";
import type { Agent, QuestionDto, Task } from "../../generated";
import { AppDialog, Button } from "../../ui";
import type { QuestionDialogController } from "./question-dialog-state";
import { draftOf, dropDraft, hasAnswer } from "./question-draft";
import { QuestionForm } from "./question-form";
import { askersLine, taskTitleOf, waitedFor } from "./question-labels";
import { waitingSince } from "./user-questions";

export type QuestionDialogProps = {
  readonly dialog: QuestionDialogController;
  readonly client: DaemonClient;
  /** The questions still waiting for the user. */
  readonly questions: readonly QuestionDto[];
  readonly agents: readonly Agent[];
  readonly tasks?: readonly Task[] | null;
};

/**
 * Answers a question, or all questions of one `ask_user` call. It remembers what it
 * showed: a question answered elsewhere says so instead of vanishing under the user.
 * It opens once the question it was asked for is in the list.
 */
export function QuestionDialog(props: QuestionDialogProps) {
  let memory: { target: string; group: string; questions: readonly QuestionDto[] } | null = null;
  const shown = computed((): readonly QuestionDto[] => {
    const target = props.dialog.target();
    const live = props.questions;
    if (target == null) {
      memory = null;
      return [];
    }
    if (memory?.target !== target) {
      const found = live.find((question) => question.id === target);
      if (found == null) {
        memory = null;
        return [];
      }
      memory = { target, group: found.group ?? found.id, questions: [] };
    }
    const group = memory.group;
    const byId = new Map(memory.questions.map((question) => [question.id, question]));
    for (const question of live) {
      if ((question.group ?? question.id) === group) {
        byId.set(question.id, question);
      }
    }
    memory.questions = [...byId.values()].sort((a, b) => (a.position ?? 0) - (b.position ?? 0));
    return memory.questions;
  });

  return (
    <AppDialog
      open={shown().length > 0}
      animation="fade"
      accessibilityLabel="Question"
      onOpenChange={({ open }) => {
        if (!open) {
          props.dialog.close();
        }
      }}
      class="m-auto w-[600px] max-w-[92%] max-h-[90%] shrink rounded-(--radius-panel) bg-card border border-border shadow-sm"
    >
      <If when={shown().length > 0}>
        <QuestionDialogBody {...props} shown={shown()} />
      </If>
    </AppDialog>
  );
}

function QuestionDialogBody(
  props: QuestionDialogProps & { readonly shown: readonly QuestionDto[] },
) {
  const busy = signal(false);
  const error = signal<string | null>(null);
  const sent = signal<readonly string[]>([]);
  const link = watchLink(() => props.client);
  const waiting = (id: string): boolean => props.questions.some((question) => question.id === id);
  const pending = (): QuestionDto[] =>
    props.shown.filter((question) => waiting(question.id) && !sent().includes(question.id));
  const ready = (): boolean =>
    link.up() &&
    pending().length > 0 && pending().every((question) => hasAnswer(draftOf(question.id)));

  function close(): void {
    for (const question of props.shown) {
      if (!waiting(question.id)) {
        dropDraft(question.id);
      }
    }
    props.dialog.close();
  }

  async function run(action: (question: QuestionDto) => Promise<unknown>): Promise<void> {
    const questions = pending();
    if (busy() || questions.length === 0) {
      return;
    }
    busy.set(true);
    error.set(null);
    try {
      for (const question of questions) {
        await action(question);
        dropDraft(question.id);
        sent.set([...sent(), question.id]);
      }
      props.dialog.close();
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      busy.set(false);
    }
  }

  function send(): void {
    if (!ready()) {
      return;
    }
    void run((question) => {
      const draft = draftOf(question.id);
      return answerQuestion(
        props.client,
        question.id,
        draft.text().trim(),
        draft.saveAsRule() ? "rule" : undefined,
        draft.chosen(),
      );
    });
  }

  keymap.bind("mod+enter", send, { when: "always" });

  const first = () => props.shown[0]!;
  const single = () => props.shown.length === 1;
  const stateOf = (question: QuestionDto): string => {
    if (sent().includes(question.id)) {
      return busy() || error() != null ? "Sent" : "";
    }
    if (!waiting(question.id)) {
      return busy() ? "" : "Answered or closed elsewhere";
    }
    if (single()) {
      return "";
    }
    return hasAnswer(draftOf(question.id)) ? "Ready" : "Needs an answer";
  };
  const closed = (): boolean => !busy() && pending().length === 0;

  return (
    <View testID="question-dialog" class="min-h-0 shrink gap-3 p-4">
      <View class="gap-0.5">
        <Text class="text-[13px] font-semibold text-foreground">
          {`${askersLine(first(), props.agents)} · ${waitedFor(waitingSince(first()), Date.now())}`}
        </Text>
        <If when={taskTitleOf(first(), props.tasks) !== ""}>
          <Text class="text-[12px] text-muted-foreground">
            {taskTitleOf(first(), props.tasks)}
          </Text>
        </If>
      </View>
      <Scroll testID="question-dialog-scroll" class="shrink min-h-0" contentClass="gap-5">
        <Each of={props.shown} key={(question: QuestionDto) => question.id}>
          {(question, index) => (
            <QuestionForm
              question={question()}
              draft={draftOf(question().id)}
              index={index()}
              heading={single() ? "" : `Question ${index() + 1} of ${props.shown.length}`}
              state={stateOf(question())}
              open={waiting(question().id) && !sent().includes(question().id)}
              disabled={busy()}
            />
          )}
        </Each>
      </Scroll>
      <If when={!link.up() && !closed()}>
        <Text testID="question-dialog-offline" class="text-[12px] leading-[16px] text-s-wait">
          Not connected to the device that asked. Your answer is kept; send it once it is back.
        </Text>
      </If>
      <If when={error() != null}>
        <Text testID="question-answer-error" class="text-[12px] leading-[16px] text-destructive">
          {error()}
        </Text>
      </If>
      <If
        when={closed()}
        else={
          <View class="flex-row items-center gap-2 flex-wrap">
            <Button
              testID="question-dialog-dismiss"
              label={pending().length > 1 ? "Dismiss all" : "Dismiss"}
              size="sm"
              variant="ghost"
              disabled={busy()}
              onPress={() => void run((question) => cancelQuestion(props.client, question.id))}
            />
            <Button
              testID="question-answer-send"
              label="Send"
              size="sm"
              variant="primary"
              class="ml-auto"
              disabled={!ready() || busy()}
              busy={busy()}
              onPress={send}
            />
          </View>
        }
      >
        <View class="flex-row items-center gap-2">
          <Text testID="question-dialog-closed" class="flex-1 min-w-0 text-[12px] text-muted-foreground">
            This was answered or closed elsewhere.
          </Text>
          <Button testID="question-dialog-close" label="Close" size="sm" onPress={close} />
        </View>
      </If>
    </View>
  );
}

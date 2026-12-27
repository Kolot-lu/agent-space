import { Text, View, signal } from "nsh";
import {
  answerQuestion,
  errorMessage,
  type DaemonClient,
} from "../../api";
import type { QuestionId, QuestionOptionDto } from "../../generated";
import { Button, Checkbox, TextInput } from "../../ui";

export type QuestionAnswerBoxProps = {
  readonly client: DaemonClient;
  readonly questionId: QuestionId;
  readonly options?: readonly QuestionOptionDto[];
  /** Several options may be chosen. */
  readonly multiple?: boolean;
  readonly onAnswered?: () => void;
  /** Adds Dismiss: withdraws the question; the agent learns that this was not a yes. */
  readonly onDismiss?: () => Promise<unknown>;
};

function createDraft() {
  return {
    text: signal(""),
    chosen: signal<readonly number[]>([]),
    saveAsRule: signal(false),
  };
}

/** Half-written answers by question: they outlive the row and the screen that shows it. */
const drafts = new Map<QuestionId, ReturnType<typeof createDraft>>();

function draftOf(id: QuestionId): ReturnType<typeof createDraft> {
  let draft = drafts.get(id);
  if (draft == null) {
    draft = createDraft();
    drafts.set(id, draft);
  }
  return draft;
}

/**
 * Inline answer: the proposed options, the user's own words, Save as rule, Send, Dismiss.
 * Choosing an option only selects it: an answer can be an approval, so only Send sends.
 */
export function QuestionAnswerBox(props: QuestionAnswerBoxProps) {
  const draft = draftOf(props.questionId);
  const sending = signal(false);
  const error = signal<string | null>(null);
  const options = () => props.options ?? [];

  async function send(chosen: readonly number[]): Promise<void> {
    const text = draft.text().trim();
    if (sending()) {
      return;
    }
    if (text === "" && chosen.length === 0) {
      error.set("Enter an answer.");
      return;
    }
    sending.set(true);
    error.set(null);
    try {
      await answerQuestion(
        props.client,
        props.questionId,
        text,
        draft.saveAsRule() ? "rule" : undefined,
        chosen,
      );
      drafts.delete(props.questionId);
      draft.text.set("");
      draft.chosen.set([]);
      props.onAnswered?.();
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      sending.set(false);
    }
  }

  async function dismiss(): Promise<void> {
    if (sending() || props.onDismiss == null) {
      return;
    }
    sending.set(true);
    error.set(null);
    try {
      await props.onDismiss();
      drafts.delete(props.questionId);
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      sending.set(false);
    }
  }

  function choose(index: number): void {
    const chosen = draft.chosen();
    if (chosen.includes(index)) {
      draft.chosen.set(chosen.filter((item) => item !== index));
    } else {
      draft.chosen.set(
        props.multiple === true ? [...chosen, index].sort((a, b) => a - b) : [index],
      );
    }
  }

  return (
    <View testID="question-answer-box" class="gap-2">
      <If when={options().length > 0}>
        <View class="gap-1">
          <Each of={options()} key={(option: QuestionOptionDto) => option.label}>
            {(option, index) => (
              <View class="gap-0.5">
                <Button
                  testID={`question-option-${index()}`}
                  label={`${draft.chosen().includes(index()) ? "✓ " : ""}${option().label}${
                    option().recommended ? " (recommended)" : ""
                  }`}
                  size="sm"
                  variant={draft.chosen().includes(index()) ? "primary" : "default"}
                  disabled={sending()}
                  onPress={() => choose(index())}
                />
                <If when={(option().description ?? "") !== ""}>
                  <Text class="text-[11px] leading-[14px] text-muted-foreground">
                    {option().description ?? ""}
                  </Text>
                </If>
              </View>
            )}
          </Each>
        </View>
      </If>
      <TextInput
        testID="question-answer-input"
        value={draft.text()}
        multiline
        placeholder={options().length > 0 ? "Or write your own answer…" : "Your answer…"}
        accessibilityLabel="Your answer"
        disabled={sending()}
        onChange={(value) => draft.text.set(value)}
        class="min-h-[56px]"
      />
      <View class="flex-row items-center gap-3 flex-wrap">
        <Checkbox
          testID="question-save-as-rule"
          checked={draft.saveAsRule()}
          disabled={sending()}
          accessibilityLabel="Save as rule"
          onChange={(checked) => draft.saveAsRule.set(checked)}
        >
          <Text class="text-[12px] leading-[16px] text-foreground">
            Save as rule
          </Text>
        </Checkbox>
        <Button
          testID="question-answer-send"
          label="Send"
          size="sm"
          variant="primary"
          disabled={sending()}
          busy={sending()}
          onPress={() => void send(draft.chosen())}
        />
        <If when={props.onDismiss != null}>
          <Button
            testID="question-dismiss"
            label="Dismiss"
            size="sm"
            variant="ghost"
            class="ml-auto"
            disabled={sending()}
            onPress={() => void dismiss()}
          />
        </If>
      </View>
      <If when={error() != null && error() !== ""}>
        <Text
          testID="question-answer-error"
          class="text-[12px] leading-[16px] text-destructive"
        >
          {error()}
        </Text>
      </If>
    </View>
  );
}

import { Text, View, signal } from "nsh";
import {
  answerQuestion,
  errorMessage,
  type DaemonClient,
} from "../../api";
import type { QuestionId } from "../../generated";
import { Button, Checkbox, TextInput } from "../../ui";

export type QuestionAnswerBoxProps = {
  readonly client: DaemonClient;
  readonly questionId: QuestionId;
  readonly onAnswered?: () => void;
};

/**
 * Inline answer: textarea, Save as rule, Send. Disables while sending.
 */
export function QuestionAnswerBox(props: QuestionAnswerBoxProps) {
  const draft = signal("");
  const saveAsRule = signal(false);
  const sending = signal(false);
  const error = signal<string | null>(null);

  async function send(): Promise<void> {
    const text = draft().trim();
    if (text === "" || sending()) {
      if (text === "") {
        error.set("Enter an answer.");
      }
      return;
    }
    sending.set(true);
    error.set(null);
    try {
      await answerQuestion(
        props.client,
        props.questionId,
        text,
        saveAsRule() ? "rule" : undefined,
      );
      draft.set("");
      props.onAnswered?.();
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      sending.set(false);
    }
  }

  return (
    <View testID="question-answer-box" class="gap-2">
      <TextInput
        testID="question-answer-input"
        value={draft()}
        multiline
        placeholder="Your answer…"
        accessibilityLabel="Your answer"
        disabled={sending()}
        onChange={(value) => draft.set(value)}
        class="min-h-[56px]"
      />
      <View class="flex-row items-center gap-3 flex-wrap">
        <Checkbox
          testID="question-save-as-rule"
          checked={saveAsRule()}
          disabled={sending()}
          accessibilityLabel="Save as rule"
          onChange={(checked) => saveAsRule.set(checked)}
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
          onPress={() => void send()}
        />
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

import { Text, View } from "nsh";
import { Button, TextInput } from "../../ui";

export const SEND_BACK_MAX = 4000;

export type ReviewSendBackProps = {
  readonly comment: string;
  readonly onCommentChange: (value: string) => void;
  readonly onSend: () => void;
  readonly busy: boolean;
  readonly error: string | null;
};

/**
 * "Or send back" textarea + button with length validation feedback.
 */
export function ReviewSendBack(props: ReviewSendBackProps) {
  const tooLong = () => props.comment.length > SEND_BACK_MAX;
  const canSend = () =>
    props.comment.trim().length > 0 && !tooLong() && !props.busy;
  return (
    <View testID="review-send-back" class="gap-2">
      <Text class="text-[12px] font-medium text-foreground mt-1.5">
        Or send back
      </Text>
      <TextInput
        testID="review-send-back-input"
        multiline
        value={props.comment}
        onChange={props.onCommentChange}
        disabled={props.busy}
        placeholder="What should change? The agent gets this as a comment."
        accessibilityLabel="Send back comment"
        class="min-h-[52px]"
      />
      <If when={tooLong() || props.error != null}>
        <Text
          testID="review-send-back-error"
          class="text-[12px] leading-[16px] text-destructive"
        >
          {tooLong()
            ? `Comment must be at most ${SEND_BACK_MAX} characters.`
            : (props.error ?? "")}
        </Text>
      </If>
      <Button
        testID="review-send-back-button"
        label="Send back with comment"
        icon="message"
        disabled={!canSend()}
        busy={props.busy}
        onPress={props.onSend}
        class="self-start"
      />
    </View>
  );
}

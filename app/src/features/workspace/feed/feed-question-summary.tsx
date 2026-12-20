import { Text, View } from "nsh";
import type { QuestionDto } from "../../../generated";
import { Icon, Panel } from "../../../ui";

export type FeedQuestionSummaryProps = {
  readonly questions: readonly QuestionDto[];
};

/**
 * Side-panel count of questions escalated to the user.
 */
export function FeedQuestionSummary(props: FeedQuestionSummaryProps) {
  const escalated = () =>
    props.questions.filter((question) => question.status === "escalated");
  const first = () => escalated()[0];
  return (
    <If when={escalated().length > 0}>
      <Panel testID="feed-question-summary" class="px-2.5 py-2 mt-3">
        <View class="flex-row items-center gap-2">
          <Icon name="message" size={14} color="s-wait" decorative />
          <View class="flex-1 min-w-0">
            <Text class="text-[13px] leading-[18px] text-foreground">
              {escalated().length === 1
                ? "1 question"
                : `${escalated().length} questions`}
            </Text>
            <Text class="text-[12px] leading-[16px] text-muted-foreground truncate">
              {first()?.text ?? ""}
            </Text>
          </View>
        </View>
      </Panel>
    </If>
  );
}

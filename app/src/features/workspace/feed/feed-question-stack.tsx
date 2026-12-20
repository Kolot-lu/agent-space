import { View } from "nsh";
import type { DaemonClient } from "../../../api";
import type { Agent, QuestionDto, Task } from "../../../generated";
import { FeedQuestionCard } from "./feed-question-card";

export type FeedQuestionStackProps = {
  readonly questions: readonly QuestionDto[];
  readonly client: DaemonClient;
  readonly agents: readonly Agent[];
  readonly tasks?: readonly Task[] | null;
  readonly highlightId?: string | null;
};

/**
 * Escalated questions pinned above the Feed stream.
 */
export function FeedQuestionStack(props: FeedQuestionStackProps) {
  const escalated = () =>
    props.questions.filter((question) => question.status === "escalated");
  return (
    <If when={escalated().length > 0}>
      <View testID="feed-question-stack" class="px-5 pt-3 gap-2 flex-none">
        <Each of={escalated()} key={(question: QuestionDto) => question.id}>
          {(question) => (
            <FeedQuestionCard
              question={question()}
              client={props.client}
              agents={props.agents}
              tasks={props.tasks}
              highlighted={props.highlightId === question().id}
            />
          )}
        </Each>
      </View>
    </If>
  );
}

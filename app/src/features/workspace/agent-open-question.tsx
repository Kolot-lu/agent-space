import { View } from "nsh";
import type { Agent, QuestionDto } from "../../generated";
import { QuestionBubble } from "../questions";

export type AgentOpenQuestionProps = {
  readonly question: QuestionDto | undefined;
  readonly agents?: readonly Agent[];
};

/**
 * Open question bubble in the agent view.
 */
export function AgentOpenQuestion(props: AgentOpenQuestionProps) {
  return (
    <If when={props.question}>
      {(question) => (
        <View testID="agent-open-question" class="px-5 pt-3 flex-none">
          <QuestionBubble question={question()} agents={props.agents} />
        </View>
      )}
    </If>
  );
}

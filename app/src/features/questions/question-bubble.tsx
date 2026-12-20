import { Text, View } from "nsh";
import type { Agent, AnswerSourceDto, QuestionDto } from "../../generated";
import { Panel, StatusPill } from "../../ui";
import { answerSourceLine, questionStateView } from "./question-state";

export type QuestionBubbleProps = {
  readonly question: QuestionDto;
  readonly agents?: readonly Agent[];
  readonly testID?: string;
};

/**
 * Question text, optional context, state chip, and answer source line.
 */
export function QuestionBubble(props: QuestionBubbleProps) {
  const source = () => props.question.answer?.source ?? null;
  const agentName = () => agentNameOf(props.agents, source());
  const state = () =>
    questionStateView(props.question.status, source(), agentName());
  const context = () => props.question.context?.trim() ?? "";
  const answer = () => props.question.answer;
  return (
    <Panel
      testID={props.testID ?? `question-bubble-${props.question.id}`}
      class="px-3 py-2.5 gap-1.5"
    >
      <View class="flex-row items-center gap-2 flex-wrap">
        <Text class="flex-1 min-w-0 text-[12px] leading-[16px] font-semibold text-foreground">
          Question to coordinator
        </Text>
        <StatusPill
          testID={`question-state-${props.question.id}`}
          kind={state().tone}
          label={state().label}
        />
      </View>
      <Text class="text-[13px] leading-[18px] text-foreground">
        {props.question.text}
      </Text>
      <If when={context() !== ""}>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">
          {context()}
        </Text>
      </If>
      <If when={answer() != null}>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">
          {`${answerSourceLine(answer()!.source, agentName())}: ${answer()!.text}`}
        </Text>
      </If>
    </Panel>
  );
}

function agentNameOf(
  agents: readonly Agent[] | undefined,
  source: AnswerSourceDto | null,
): string {
  if (source == null || source.type !== "agent" || agents == null) {
    return "";
  }
  return agents.find((agent) => agent.id === source.id)?.name ?? "";
}

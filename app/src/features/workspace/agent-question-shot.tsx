import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import type { Agent, QuestionDto } from "../../generated";
import { createQuestionFakeClient } from "../questions/question-fake-client";
import { AgentDetail } from "./agent-detail";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "./sample-agents";

const FRONTEND: Agent = {
  ...SAMPLE_AGENTS[0]!,
  status: { type: "running" },
};

const QUESTION: QuestionDto = {
  id: "ffffffff-ffff-4fff-8fff-fffffffffff3",
  project: SAMPLE_WORKSPACE_PROJECT.id,
  task: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa2",
  asker: FRONTEND.id,
  text: "Should checkout show prices including VAT, or VAT as a separate line?",
  context: "frontend continues with other steps meanwhile.",
  blocking: true,
  status: "escalated",
  answer: null,
  inbox_message: null,
  escalate_note: null,
  created_at: 1_700_000_120_000,
  updated_at: 1_700_000_122_000,
  answered_at: null,
  escalated_at: 1_700_000_122_000,
};

/**
 * Agent view shot with a blocking question waiting on the user.
 */
function AgentQuestionShot() {
  const fake = createQuestionFakeClient((command) =>
    command.type === "list_questions"
      ? { ok: { type: "questions", questions: [QUESTION] } }
      : command.type === "tail_events"
        ? { ok: { type: "agent_events", events: [] } }
        : { ok: { type: "done" } },
  );
  return (
    <View class="flex-1 bg-background">
      <If when={fake.ready()}>
        <AgentDetail
          agent={FRONTEND}
          agents={SAMPLE_AGENTS}
          client={fake.client}
        />
      </If>
    </View>
  );
}

mount(() => (
  <Window id="agent-question-shot">
    <AgentQuestionShot />
  </Window>
));

import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { CommandOutput } from "../../generated";
import { QuestionAnswerBox } from "./question-answer-box";
import { createQuestionFakeClient } from "./question-fake-client";

const QUESTION_ID = "ffffffff-ffff-4fff-8fff-fffffffffff1";

/**
 * Isolated answer box against a fake daemon.
 */
export function mountAnswerHarness(fail: boolean): void {
  function Harness() {
    const last = signal("");
    const fake = createQuestionFakeClient((command) => {
      if (command.type !== "answer_question") {
        return { ok: { type: "done" } };
      }
      last.set(`${command.answer}|${command.save_as ?? ""}`);
      if (fail) {
        return { fail: "answer failed" };
      }
      return { ok: answeredOutput(command.answer) };
    });
    return (
      <View class="flex-1 p-4 gap-2">
        <If when={fake.ready()}>
          <QuestionAnswerBox client={fake.client} questionId={QUESTION_ID} />
        </If>
        <Text testID="answer-last-command">{last()}</Text>
      </View>
    );
  }

  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}

function answeredOutput(answer: string): CommandOutput {
  return {
    type: "question",
    question: {
      id: QUESTION_ID,
      project: "11111111-1111-4111-8111-111111111111",
      task: null,
      asker: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
      text: "Need a decision",
      context: null,
      blocking: true,
      status: "answered",
      answer: { text: answer, source: { type: "user" }, at: 1 },
      inbox_message: null,
      escalate_note: null,
      created_at: 1,
      updated_at: 2,
      answered_at: 2,
      escalated_at: 1,
    },
  };
}

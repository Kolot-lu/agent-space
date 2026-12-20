import { expect, test } from "nsh/test";
import type { QuestionDto } from "../../generated";
import { questionWaitLabel } from "./question-waiting";

const ASKER = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

function question(
  patch: Partial<QuestionDto> & Pick<QuestionDto, "status" | "blocking">,
): QuestionDto {
  return {
    id: "ffffffff-ffff-4fff-8fff-fffffffffff1",
    project: "11111111-1111-4111-8111-111111111111",
    task: null,
    asker: ASKER,
    text: "Need a decision",
    context: null,
    answer: null,
    inbox_message: null,
    escalate_note: null,
    created_at: 1,
    updated_at: 1,
    answered_at: null,
    escalated_at: null,
    ...patch,
  };
}

test("blocking escalated question marks the agent Waiting on you", () => {
  expect(
    questionWaitLabel(ASKER, [
      question({ status: "escalated", blocking: true }),
    ]),
  ).toBe("Waiting on you");
});

test("non-blocking escalated question does not set a waiting status", () => {
  expect(
    questionWaitLabel(ASKER, [
      question({ status: "escalated", blocking: false }),
    ]),
  ).toBe(null);
});

test("blocking open question marks Waiting on coordinator", () => {
  expect(
    questionWaitLabel(ASKER, [question({ status: "open", blocking: true })]),
  ).toBe("Waiting on coordinator");
});

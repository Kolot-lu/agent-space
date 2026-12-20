import { expect, test } from "nsh/test";
import type { Message, QuestionDto } from "../../generated";
import { questionForMessage, questionIdOfMessage } from "./question-match";

const QUESTION: QuestionDto = {
  id: "ffffffff-ffff-4fff-8fff-fffffffffff1",
  project: "11111111-1111-4111-8111-111111111111",
  task: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa2",
  asker: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
  text: "Should checkout show prices including VAT?",
  context: null,
  blocking: true,
  status: "escalated",
  answer: null,
  escalate_note: null,
  created_at: 1,
  updated_at: 1,
  answered_at: null,
  escalated_at: 1,
};

function message(extra: Record<string, unknown> = {}): Message {
  return {
    id: "mmmmmmmm-mmmm-4mmm-8mmm-mmmmmmmmmmm1",
    project_id: QUESTION.project,
    from: { type: "agent", id: QUESTION.asker },
    to: { type: "agent", id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb" },
    kind: "question",
    subject: "question",
    body: QUESTION.text,
    created_at: 1,
    ...extra,
  } as Message;
}

test("a message without a question id does not match", () => {
  expect(questionIdOfMessage(message())).toBe(undefined);
  expect(questionForMessage(message(), [QUESTION])).toBe(undefined);
});

test("a message that carries a question id matches that question", () => {
  const row = message({ question: QUESTION.id });
  expect(questionForMessage(row, [QUESTION])?.id).toBe(QUESTION.id);
});

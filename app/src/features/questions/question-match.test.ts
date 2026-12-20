import { expect, test } from "nsh/test";
import type { Message, QuestionDto } from "../../generated";
import { questionForMessage } from "./question-match";

const INBOX_ID = "mmmmmmmm-mmmm-4mmm-8mmm-mmmmmmmmmmm1";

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
  inbox_message: INBOX_ID,
  escalate_note: null,
  created_at: 1,
  updated_at: 1,
  answered_at: null,
  escalated_at: 1,
};

function message(patch: Partial<Message> = {}): Message {
  return {
    id: "nnnnnnnn-nnnn-4nnn-8nnn-nnnnnnnnnnn1",
    project_id: QUESTION.project,
    from: { type: "agent", id: QUESTION.asker },
    to: { type: "agent", id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb" },
    kind: "question",
    subject: "question",
    body: QUESTION.text,
    created_at: 1,
    ...patch,
  };
}

test("the question mail matches by id", () => {
  const row = message({ id: INBOX_ID });
  expect(questionForMessage(row, [QUESTION])?.id).toBe(QUESTION.id);
});

test("the answer mail matches by reply_to", () => {
  const row = message({
    id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa9",
    kind: "answer",
    subject: "answer",
    reply_to: INBOX_ID,
  });
  expect(questionForMessage(row, [QUESTION])?.id).toBe(QUESTION.id);
});

test("an unrelated message does not match", () => {
  expect(questionForMessage(message(), [QUESTION])).toBe(undefined);
});

test("a message with the same text but a different id does not match", () => {
  const row = message({
    id: "cccccccc-cccc-4ccc-8ccc-ccccccccccc1",
    body: QUESTION.text,
  });
  expect(questionForMessage(row, [QUESTION])).toBe(undefined);
});

import { untracked } from "nsh";
import type {
  Command,
  CommandOutput,
  QuestionDto,
  RequestId,
} from "../../../generated";
import { FEED_PROJECT } from "./feed-fixtures";

type ReplyOk = (id: RequestId, output: CommandOutput) => void;
type ReplyFail = (id: RequestId, message: string) => void;
type PushChanged = (question: QuestionDto) => void;
type QuestionStore = {
  (): QuestionDto[];
  set(value: QuestionDto[]): void;
};

/**
 * Fake-daemon replies for question list / get / answer.
 */
export function replyQuestionCommand(
  command: Command,
  id: RequestId,
  liveQuestions: QuestionStore,
  replyOk: ReplyOk,
  replyFail: ReplyFail,
  onAnswered: PushChanged,
): boolean {
  if (command.type === "list_questions") {
    const rows = untracked(() => liveQuestions());
    const questions = command.open_only
      ? rows.filter(
          (row) => row.status === "open" || row.status === "escalated",
        )
      : rows;
    replyOk(id, { type: "questions", questions });
    return true;
  }
  if (command.type === "get_question") {
    const found = untracked(() => liveQuestions()).find(
      (row) => row.id === command.id,
    );
    if (found == null) {
      replyFail(id, "question not found");
      return true;
    }
    replyOk(id, { type: "question", question: found });
    return true;
  }
  if (command.type !== "answer_question") {
    return false;
  }
  const current = untracked(() => liveQuestions()).find(
    (row) => row.id === command.id,
  );
  if (current == null) {
    replyFail(id, "question not found");
    return true;
  }
  const answered: QuestionDto = {
    ...current,
    status: "answered",
    answer: {
      text: command.answer,
      source: { type: "user" },
      at: current.updated_at + 1,
    },
    answered_at: current.updated_at + 1,
  };
  liveQuestions.set([answered]);
  replyOk(id, { type: "question", question: answered });
  onAnswered(answered);
  return true;
}

export function questionChangedEvent(question: QuestionDto) {
  return {
    type: "question_changed" as const,
    project: FEED_PROJECT.id,
    question: question.id,
  };
}

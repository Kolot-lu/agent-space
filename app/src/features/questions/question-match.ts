import type { Message, QuestionDto, QuestionId } from "../../generated";

/**
 * Question id carried by a mailbox message, if the wire includes one.
 * The current Message DTO has no question field.
 */
export function questionIdOfMessage(message: Message): QuestionId | undefined {
  const row = message as Message & {
    readonly question?: unknown;
    readonly question_id?: unknown;
  };
  if (typeof row.question === "string" && row.question !== "") {
    return row.question;
  }
  if (typeof row.question_id === "string" && row.question_id !== "") {
    return row.question_id;
  }
  return undefined;
}

/**
 * Matches a timeline message to a question only by an explicit question id.
 * Does not infer from text, subject, or timing.
 */
export function questionForMessage(
  message: Message,
  questions: readonly QuestionDto[],
): QuestionDto | undefined {
  const id = questionIdOfMessage(message);
  if (id == null) {
    return undefined;
  }
  return questions.find((question) => question.id === id);
}

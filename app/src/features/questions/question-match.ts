import type { Message, QuestionDto, QuestionId } from "../../generated";

function matchesInbox(
  message: Message,
  inbox: QuestionDto["inbox_message"],
): boolean {
  if (inbox == null) {
    return false;
  }
  return message.id === inbox || message.reply_to === inbox;
}

/**
 * Question id of the question whose coordinator mail is this message or its reply.
 */
export function questionIdOfMessage(
  message: Message,
  questions: readonly QuestionDto[],
): QuestionId | undefined {
  return questionForMessage(message, questions)?.id;
}

/**
 * Matches a timeline message to a question by the coordinator inbox mail id.
 * The question mail matches by `id`; the answer mail matches by `reply_to`.
 */
export function questionForMessage(
  message: Message,
  questions: readonly QuestionDto[],
): QuestionDto | undefined {
  return questions.find((question) =>
    matchesInbox(message, question.inbox_message),
  );
}

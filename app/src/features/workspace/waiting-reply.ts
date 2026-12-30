import type { QuestionDto } from "../../generated";

/** The context KAS gives a question it made from a coordinator reply that asked in plain text. */
export const WAITING_REPLY_CONTEXT = "Coordinator is waiting for your answer";

/** Texts of the open questions KAS made from coordinator replies. */
export function waitingReplyTexts(
  questions: readonly QuestionDto[],
): readonly string[] {
  return questions
    .filter((question) => question.context === WAITING_REPLY_CONTEXT)
    .map((question) => question.text.replace(/^…/, "").trim())
    .filter((text) => text !== "");
}

/** Whether a reply's last paragraph is one of those questions, so it still waits for an answer. */
export function replyIsWaiting(
  reply: string,
  waiting: readonly string[],
): boolean {
  if (waiting.length === 0) {
    return false;
  }
  const paragraphs = reply.trim().split(/\n\s*\n/);
  const last = (paragraphs[paragraphs.length - 1] ?? "").trim();
  return waiting.some((text) => last.endsWith(text));
}

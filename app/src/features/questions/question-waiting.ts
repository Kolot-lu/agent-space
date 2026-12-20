import type { AgentId, QuestionDto } from "../../generated";

export type QuestionWaitLabel = "Waiting on you" | "Waiting on coordinator";

/**
 * Derived wait status for an asker. Only a blocking open question counts.
 * Escalated → waiting on you; open → waiting on coordinator.
 */
export function questionWaitLabel(
  asker: AgentId,
  questions: readonly QuestionDto[],
): QuestionWaitLabel | null {
  const blocking = questions.filter(
    (question) =>
      question.asker === asker &&
      question.blocking &&
      (question.status === "open" || question.status === "escalated"),
  );
  if (blocking.some((question) => question.status === "escalated")) {
    return "Waiting on you";
  }
  if (blocking.some((question) => question.status === "open")) {
    return "Waiting on coordinator";
  }
  return null;
}

/**
 * Newest open question asked by this agent, if any.
 */
export function openQuestionForAsker(
  asker: AgentId,
  questions: readonly QuestionDto[],
): QuestionDto | undefined {
  return questions.find(
    (question) =>
      question.asker === asker &&
      (question.status === "open" || question.status === "escalated"),
  );
}

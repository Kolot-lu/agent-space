import type {
  ProjectId,
  QuestionDto,
  QuestionId,
  SaveAsDto,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Newest questions of a project (`list_questions`).
 */
export async function listQuestions(
  client: DaemonClient,
  project: ProjectId,
  openOnly: boolean,
  limit: number,
): Promise<QuestionDto[]> {
  const outcome = await client.request({
    type: "list_questions",
    project,
    open_only: openOnly,
    limit,
  });
  return expectOutput(outcome, "questions", "list_questions").questions;
}

/**
 * Loads one question by id (`get_question`).
 */
export async function getQuestion(
  client: DaemonClient,
  id: QuestionId,
): Promise<QuestionDto> {
  const outcome = await client.request({ type: "get_question", id });
  return expectOutput(outcome, "question", "get_question").question;
}

/**
 * Answers a question as the user (`answer_question`).
 */
export async function answerQuestion(
  client: DaemonClient,
  id: QuestionId,
  answer: string,
  saveAs?: SaveAsDto,
  chosen: readonly number[] = [],
): Promise<QuestionDto> {
  const outcome = await client.request({
    type: "answer_question",
    id,
    answer,
    ...(chosen.length > 0 ? { chosen: [...chosen] } : {}),
    ...(saveAs != null ? { save_as: saveAs } : {}),
  });
  return expectOutput(outcome, "question", "answer_question").question;
}

/**
 * Escalates a question to the user (`escalate_question`).
 */
export async function escalateQuestion(
  client: DaemonClient,
  id: QuestionId,
  note?: string,
): Promise<QuestionDto> {
  const outcome = await client.request({
    type: "escalate_question",
    id,
    ...(note != null ? { note } : {}),
  });
  return expectOutput(outcome, "question", "escalate_question").question;
}

/**
 * Cancels an open or escalated question (`cancel_question`).
 */
export async function cancelQuestion(
  client: DaemonClient,
  id: QuestionId,
): Promise<QuestionDto> {
  const outcome = await client.request({ type: "cancel_question", id });
  return expectOutput(outcome, "question", "cancel_question").question;
}

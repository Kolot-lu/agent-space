import type { DaemonClient } from "../../api";
import { listMessages, listQuestions } from "../../api";
import type {
  Message,
  QuestionDto,
  Task,
  TimelineEntry,
} from "../../generated";
import { questionForMessage } from "../questions";

const QUESTIONS_PAGE_SIZE = 50;

export type TimelineQuestionMatch = {
  readonly questions: readonly QuestionDto[];
  readonly messages: readonly Message[];
};

/**
 * Loads questions and mailbox messages used to decorate the Messages lane.
 */
export async function loadTimelineQuestions(
  client: DaemonClient,
  task: Task,
): Promise<TimelineQuestionMatch> {
  const [questions, messages] = await Promise.all([
    listQuestions(client, task.project_id, false, QUESTIONS_PAGE_SIZE),
    listMessages(client, task.project_id),
  ]);
  return { questions, messages };
}

/**
 * Question for a selected Messages-lane entry, matched by the coordinator inbox mail.
 */
export function questionForTimelineEntry(
  entry: TimelineEntry,
  match: TimelineQuestionMatch | null,
): QuestionDto | undefined {
  if (match == null || entry.target.kind !== "message") {
    return undefined;
  }
  const messageId = entry.target.message;
  const message = match.messages.find((row) => row.id === messageId);
  if (message == null) {
    return undefined;
  }
  return questionForMessage(message, match.questions);
}

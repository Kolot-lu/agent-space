import type {
  AnswerSourceDto,
  QuestionStatusDto,
} from "../../generated";
import type { StatusKind } from "../../ui";

/** Statuses that still count as waiting on someone. */
export const OPEN_QUESTION_STATUSES: readonly QuestionStatusDto[] = [
  "open",
  "escalated",
];

export type QuestionStateView = {
  readonly label: string;
  readonly tone: StatusKind;
};

const ANSWERED_SOURCES: readonly AnswerSourceDto["type"][] = [
  "coordinator",
  "memory",
  "agent",
  "user",
  "previous",
];

const ALL_STATUSES: readonly QuestionStatusDto[] = [
  "open",
  "escalated",
  "answered",
  "expired",
  "cancelled",
];

/**
 * Every status × source pair, including a missing source.
 * Used by the mapping tests.
 */
export function questionStateCases(): ReadonlyArray<{
  readonly status: QuestionStatusDto;
  readonly source: AnswerSourceDto | null;
}> {
  const sources: Array<AnswerSourceDto | null> = [
    null,
    { type: "coordinator" },
    { type: "memory", record: "memory" },
    { type: "agent", id: "agent" },
    { type: "user" },
    { type: "previous", question: "question" },
  ];
  const cases: Array<{
    readonly status: QuestionStatusDto;
    readonly source: AnswerSourceDto | null;
  }> = [];
  for (const status of ALL_STATUSES) {
    for (const source of sources) {
      cases.push({ status, source });
    }
  }
  return cases;
}

/**
 * Chip label and tone for a question. Source is used only when answered.
 */
export function questionStateView(
  status: QuestionStatusDto,
  source: AnswerSourceDto | null | undefined,
  agentName?: string,
): QuestionStateView {
  if (status === "answered") {
    return answeredView(source, agentName);
  }
  if (status === "escalated") {
    return { label: "Waiting on you", tone: "waiting" };
  }
  if (status === "open") {
    return { label: "Open", tone: "queued" };
  }
  if (status === "expired") {
    return { label: "Expired", tone: "idle" };
  }
  return { label: "Cancelled", tone: "idle" };
}

/**
 * Short source line under an answered question.
 */
export function answerSourceLine(
  source: AnswerSourceDto,
  agentName?: string,
): string {
  if (source.type === "coordinator") {
    return "Answered by coordinator";
  }
  if (source.type === "memory") {
    return "Answered from memory";
  }
  if (source.type === "agent") {
    const name = agentName?.trim() ?? "";
    return name === ""
      ? "Answered by an agent"
      : `Answered by an agent (agent ${name})`;
  }
  if (source.type === "user") {
    return "Answered by you";
  }
  return "Answered from a previous answer";
}

function answeredView(
  source: AnswerSourceDto | null | undefined,
  agentName?: string,
): QuestionStateView {
  if (source == null || !isAnswerSource(source.type)) {
    return { label: "Answered", tone: "done" };
  }
  return { label: answerSourceLine(source, agentName), tone: "done" };
}

function isAnswerSource(value: string): value is AnswerSourceDto["type"] {
  return (ANSWERED_SOURCES as readonly string[]).includes(value);
}

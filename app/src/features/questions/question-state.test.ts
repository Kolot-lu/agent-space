import { expect, test } from "nsh/test";
import type { AnswerSourceDto, QuestionStatusDto } from "../../generated";
import {
  questionStateCases,
  questionStateView,
} from "./question-state";

const AGENT_NAME = "frontend";

test("question-state maps every status and source", () => {
  for (const row of questionStateCases()) {
    const view = questionStateView(row.status, row.source, AGENT_NAME);
    expect(view.label).toBe(expectedLabel(row.status, row.source));
    expect(view.tone).toBe(expectedTone(row.status));
  }
});

function expectedLabel(
  status: QuestionStatusDto,
  source: AnswerSourceDto | null,
): string {
  if (status === "answered") {
    if (source == null) {
      return "Answered";
    }
    if (source.type === "coordinator") {
      return "Answered by coordinator";
    }
    if (source.type === "memory") {
      return "Answered from memory";
    }
    if (source.type === "agent") {
      return `Answered by an agent (agent ${AGENT_NAME})`;
    }
    if (source.type === "user") {
      return "Answered by you";
    }
    return "Answered from a previous answer";
  }
  if (status === "escalated") {
    return "Waiting on you";
  }
  if (status === "open") {
    return "Open";
  }
  if (status === "expired") {
    return "Expired";
  }
  return "Cancelled";
}

function expectedTone(status: QuestionStatusDto): string {
  if (status === "answered") {
    return "done";
  }
  if (status === "escalated") {
    return "waiting";
  }
  if (status === "open") {
    return "queued";
  }
  return "idle";
}

import type { FeedEntryDto, QuestionDto } from "../../../generated";
import {
  FEED_FRONTEND,
  FEED_PROJECT,
  TASK_CART,
} from "./feed-fixtures";

export const QUESTION_ESCALATED = "ffffffff-ffff-4fff-8fff-fffffffffff1";
export const FEED_QUESTION_LINE = "cccccccc-cccc-4ccc-8ccc-ccccccccccc5";

const T0 = 1_700_000_100_000;

export const ESCALATED_QUESTION: QuestionDto = {
  id: QUESTION_ESCALATED,
  project: FEED_PROJECT.id,
  task: TASK_CART,
  asker: FEED_FRONTEND.id,
  text: "Should checkout show prices including VAT, or VAT as a separate line?",
  context: "frontend continues with other steps meanwhile.",
  blocking: true,
  status: "escalated",
  answer: null,
  inbox_message: null,
  escalate_note: null,
  created_at: T0 + 5_000,
  updated_at: T0 + 8_000,
  answered_at: null,
  escalated_at: T0 + 8_000,
};

export const ANSWERED_QUESTION: QuestionDto = {
  ...ESCALATED_QUESTION,
  status: "answered",
  answer: {
    text: "Prices include VAT.",
    source: { type: "user" },
    at: T0 + 50_000,
  },
  answered_at: T0 + 50_000,
  updated_at: T0 + 50_000,
};

export const FEED_QUESTION_ENTRY: FeedEntryDto = {
  id: FEED_QUESTION_LINE,
  project: FEED_PROJECT.id,
  at: T0 + 8_000,
  kind: { kind: "question", question: QUESTION_ESCALATED },
  text: "waiting on user: Should checkout show prices including VAT",
};

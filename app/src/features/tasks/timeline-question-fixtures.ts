import type {
  Message,
  QuestionDto,
  Task,
  TaskTimeline,
} from "../../generated";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "../workspace/sample-agents";

export const TIMELINE_TASK_ID = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa2";
export const MEMORY_QUESTION_ID = "ffffffff-ffff-4fff-8fff-fffffffffff2";
export const WAITING_QUESTION_ID = "ffffffff-ffff-4fff-8fff-fffffffffff3";
export const MEMORY_MESSAGE_ID = "mmmmmmmm-mmmm-4mmm-8mmm-mmmmmmmmmmm2";
export const WAITING_MESSAGE_ID = "mmmmmmmm-mmmm-4mmm-8mmm-mmmmmmmmmmm3";

const T0 = 1_700_000_100_000;
const FRONTEND = SAMPLE_AGENTS[0]!;
const COORD = SAMPLE_AGENTS[1]!;

export const TIMELINE_TASK: Task = {
  id: TIMELINE_TASK_ID,
  project_id: SAMPLE_WORKSPACE_PROJECT.id,
  title: "Checkout UI",
  spec: {
    description: "Checkout UI",
    steps: [],
    files: [],
    acceptance: [],
  },
  role: "frontend",
  status: { type: "in_progress" },
  assignee: FRONTEND.id,
  depends_on: [],
  active_ms: 0,
};

export const MEMORY_QUESTION: QuestionDto = {
  id: MEMORY_QUESTION_ID,
  project: SAMPLE_WORKSPACE_PROJECT.id,
  task: TIMELINE_TASK_ID,
  asker: FRONTEND.id,
  text: "Is currency required on POST /orders?",
  context: "Decision D-7 stores money as integer cents plus currency.",
  blocking: false,
  status: "answered",
  answer: {
    text: "Required.",
    source: { type: "memory", record: "dddddddd-dddd-4ddd-8ddd-ddddddddddd1" },
    at: T0 + 12_000,
  },
  inbox_message: MEMORY_MESSAGE_ID,
  escalate_note: null,
  created_at: T0 + 10_000,
  updated_at: T0 + 12_000,
  answered_at: T0 + 12_000,
  escalated_at: null,
};

export const WAITING_QUESTION: QuestionDto = {
  id: WAITING_QUESTION_ID,
  project: SAMPLE_WORKSPACE_PROJECT.id,
  task: TIMELINE_TASK_ID,
  asker: FRONTEND.id,
  text: "Should checkout show prices including VAT, or VAT as a separate line?",
  context: "frontend continues with other steps meanwhile.",
  blocking: true,
  status: "escalated",
  answer: null,
  inbox_message: WAITING_MESSAGE_ID,
  escalate_note: null,
  created_at: T0 + 20_000,
  updated_at: T0 + 22_000,
  answered_at: null,
  escalated_at: T0 + 22_000,
};

export const TIMELINE_MESSAGES: Message[] = [
  message(MEMORY_MESSAGE_ID, MEMORY_QUESTION, T0 + 10_000),
  message(WAITING_MESSAGE_ID, WAITING_QUESTION, T0 + 20_000),
];

export const TIMELINE_WITH_QUESTIONS: TaskTimeline = {
  task: TIMELINE_TASK_ID,
  from: T0,
  to: T0 + 30_000,
  truncated: false,
  entries: [
    {
      at: T0 + 10_000,
      until: null,
      lane: "message",
      title: "question",
      target: { kind: "message", message: MEMORY_MESSAGE_ID },
    },
    {
      at: T0 + 20_000,
      until: null,
      lane: "message",
      title: "question",
      target: { kind: "message", message: WAITING_MESSAGE_ID },
    },
  ],
};

function message(id: string, question: QuestionDto, at: number): Message {
  return {
    id,
    project_id: SAMPLE_WORKSPACE_PROJECT.id,
    from: { type: "agent", id: FRONTEND.id },
    to: { type: "agent", id: COORD.id },
    kind: "question",
    subject: "question",
    body: question.text,
    created_at: at,
  };
}

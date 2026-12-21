import type {
  BranchReview,
  ReviewerPolicyDto,
  Task,
  TaskReview,
  TaskReviewRecordDto,
} from "../../generated";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "../workspace";
import { SAMPLE_MODELS, SAMPLE_PROVIDERS } from "../settings/sample-models";

export const REVIEWER_PROJECT = SAMPLE_WORKSPACE_PROJECT;
export const REVIEWER_BACKEND = SAMPLE_AGENTS.find((agent) => agent.name === "backend")!;
export const REVIEWER_TASK_ID = "11111111-1111-4111-8111-111111111301";
export const REVIEWER_OTHER_TASK = "11111111-1111-4111-8111-111111111302";

export const REVIEWER_POLICY_OFF: ReviewerPolicyDto = { enabled: false };
export const REVIEWER_POLICY_ON: ReviewerPolicyDto = { enabled: true };
export const REVIEWER_POLICY_PICKED: ReviewerPolicyDto = {
  enabled: true,
  choice: { provider: "claude", model: "opus", reasoning_effort: "high" },
};

export const REVIEWER_TASK: Task = {
  id: REVIEWER_TASK_ID,
  project_id: REVIEWER_PROJECT.id,
  title: "Session expiry",
  spec: {
    description: "Expire idle sessions after the configured timeout.",
    steps: ["Read the timeout", "Drop the session"],
    files: ["src/session.rs"],
    acceptance: ["Idle sessions close"],
  },
  role: "backend",
  status: { type: "review" },
  assignee: REVIEWER_BACKEND.id,
  depends_on: [],
  active_ms: 900_000,
  summary: "Idle sessions now expire.",
};

const BRANCH: BranchReview = {
  branch: "kas/shop/backend",
  target: "main",
  commits_ahead: 1,
  files: [
    { path: "src/session.rs", added: 18, removed: 4, binary: false },
  ],
  uncommitted_files: 0,
  conflicts: [],
};

export const REVIEWER_TASK_REVIEW: TaskReview = {
  task: REVIEWER_TASK,
  agent: REVIEWER_BACKEND.id,
  target: {
    type: "worktrees",
    repos: [
      {
        repo: "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee",
        repo_name: "main",
        review: BRANCH,
      },
    ],
  },
};

function record(
  id: string,
  state: TaskReviewRecordDto["state"],
  extra?: Partial<TaskReviewRecordDto>,
): TaskReviewRecordDto {
  return {
    id,
    project: REVIEWER_PROJECT.id,
    task: REVIEWER_TASK_ID,
    author: REVIEWER_BACKEND.id,
    state,
    findings: [],
    requested_at: 1_700_000_200_000,
    ...extra,
  };
}

export const REVIEW_QUEUED = record("bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbb001", {
  kind: "pending",
});

export const REVIEW_RUNNING = record("bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbb002", {
  kind: "running",
  reviewer: "dddddddd-dddd-4ddd-8ddd-dddddddddddd",
});

export const REVIEW_CANCELLED = record("bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbb003", {
  kind: "cancelled",
});

export const REVIEW_DONE: TaskReviewRecordDto = record(
  "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbb004",
  { kind: "done", verdict: "request_changes" },
  {
    summary: "The timeout path still leaves a live session.",
    findings: [
      {
        severity: "blocker",
        text: "Idle sessions stay signed in after the timeout.",
      },
      {
        severity: "minor",
        file: "src/session.rs",
        line: 42,
        text: "The expiry check uses wall clock instead of the idle timer.",
      },
      {
        severity: "minor",
        file: "src/session.rs",
        line: 88,
        text: "The close path skips the audit line.",
      },
      {
        severity: "nit",
        text: "Rename the timeout helper to match the rest of the module.",
      },
    ],
  },
);

export const REVIEW_EARLIER: TaskReviewRecordDto = record(
  "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbb005",
  { kind: "done", verdict: "approve" },
  { summary: "Earlier pass looked complete." },
);

export const REVIEWER_PROVIDERS = SAMPLE_PROVIDERS;
export const REVIEWER_MODELS = SAMPLE_MODELS;

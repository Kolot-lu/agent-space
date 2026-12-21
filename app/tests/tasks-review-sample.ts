import type {
  Agent,
  BranchReview,
  Task,
  TaskReview,
} from "../src/generated";
import {
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
} from "../src/features/workspace";

export const REVIEW_PROJECT = SAMPLE_WORKSPACE_PROJECT.id;
export const REVIEW_BACKEND = SAMPLE_AGENTS.find((a) => a.name === "backend")!;
export const REVIEW_FRONTEND = SAMPLE_AGENTS.find(
  (a) => a.name === "frontend",
)!;

export const REVIEW_TASK_CLEAN =
  "11111111-1111-4111-8111-111111111201" as const;
export const REVIEW_TASK_CONFLICTS =
  "11111111-1111-4111-8111-111111111202" as const;
export const REVIEW_TASK_TODO =
  "11111111-1111-4111-8111-111111111203" as const;
export const REVIEW_TASK_INPLACE =
  "11111111-1111-4111-8111-111111111204" as const;
export const REVIEW_TASK_EMPTY =
  "11111111-1111-4111-8111-111111111205" as const;
export const REVIEW_TASK_CHECKPOINTS =
  "11111111-1111-4111-8111-111111111206" as const;
export const REVIEW_TASK_CP_EMPTY =
  "11111111-1111-4111-8111-111111111207" as const;
export const REVIEW_TASK_CP_NONE =
  "11111111-1111-4111-8111-111111111208" as const;
export const REVIEW_TASK_CP_DONE =
  "11111111-1111-4111-8111-111111111209" as const;

const SPEC = {
  description: "Ship the review panel for task detail.",
  steps: ["Wire API", "Build the panel", "Cover states"],
  files: ["app/src/features/tasks/task-detail.tsx"],
  acceptance: ["Approve merges a clean branch"],
};

function baseTask(
  id: string,
  title: string,
  status: Task["status"],
  assignee?: Agent["id"],
  summary?: string,
): Task {
  return {
    id,
    project_id: REVIEW_PROJECT,
    title,
    spec: SPEC,
    role: "backend",
    status,
    assignee,
    depends_on: [],
    active_ms: 1_200_000,
    summary,
  };
}

export const INITIAL_REVIEW_TASKS: Task[] = [
  baseTask(
    REVIEW_TASK_CLEAN,
    "Review panel clean",
    { type: "review" },
    REVIEW_BACKEND.id,
    "Files listed; ready to merge.",
  ),
  baseTask(
    REVIEW_TASK_CONFLICTS,
    "Review panel conflicts",
    { type: "review" },
    REVIEW_BACKEND.id,
  ),
  baseTask(
    REVIEW_TASK_TODO,
    "Spec only task",
    { type: "todo" },
    REVIEW_FRONTEND.id,
  ),
  baseTask(
    REVIEW_TASK_INPLACE,
    "In-place approve",
    { type: "review" },
    REVIEW_BACKEND.id,
  ),
  baseTask(
    REVIEW_TASK_EMPTY,
    "Nothing to merge",
    { type: "review" },
    REVIEW_BACKEND.id,
  ),
  baseTask(
    REVIEW_TASK_CHECKPOINTS,
    "Checkpoints timeline",
    { type: "in_progress" },
    REVIEW_BACKEND.id,
  ),
  baseTask(
    REVIEW_TASK_CP_EMPTY,
    "Checkpoints empty",
    { type: "todo" },
    REVIEW_BACKEND.id,
  ),
  baseTask(
    REVIEW_TASK_CP_NONE,
    "Checkpoints no assignee",
    { type: "todo" },
  ),
  baseTask(
    REVIEW_TASK_CP_DONE,
    "Checkpoints done",
    { type: "done" },
    REVIEW_BACKEND.id,
  ),
];

const CLEAN_BRANCH: BranchReview = {
  branch: "kas/shop/backend",
  target: "main",
  commits_ahead: 2,
  files: [
    {
      path: "app/src/features/tasks/task-detail.tsx",
      added: 120,
      removed: 8,
      binary: false,
    },
    {
      path: "app/src/api/tasks.ts",
      added: 40,
      removed: 2,
      binary: false,
    },
    {
      path: "assets/icon.png",
      added: 0,
      removed: 0,
      binary: true,
    },
  ],
  uncommitted_files: 1,
  conflicts: [],
};

const CONFLICT_BRANCH: BranchReview = {
  ...CLEAN_BRANCH,
  files: CLEAN_BRANCH.files.slice(0, 2),
  uncommitted_files: 0,
  conflicts: ["app/src/api/tasks.ts"],
};

const EMPTY_BRANCH: BranchReview = {
  branch: "kas/shop/backend",
  target: "main",
  commits_ahead: 0,
  files: [],
  uncommitted_files: 0,
  conflicts: [],
};

export function reviewForTask(task: Task): TaskReview {
  if (task.id === REVIEW_TASK_INPLACE) {
    return { task, agent: REVIEW_BACKEND.id, target: { type: "in_place" } };
  }
  // After merge (or when the branch is clean) the daemon reports nothing to merge.
  if (task.status.type === "done") {
    return worktreeReview(task, EMPTY_BRANCH);
  }
  if (task.id === REVIEW_TASK_CONFLICTS) {
    return worktreeReview(task, CONFLICT_BRANCH);
  }
  if (task.id === REVIEW_TASK_EMPTY) {
    return worktreeReview(task, EMPTY_BRANCH);
  }
  // A later task_saved with a bumped active_ms simulates new commits on the branch.
  if (task.id === REVIEW_TASK_CLEAN && task.active_ms > 1_200_000) {
    return worktreeReview(task, {
      ...CLEAN_BRANCH,
      commits_ahead: 3,
      files: [
        ...CLEAN_BRANCH.files,
        {
          path: "app/src/features/tasks/plural.ts",
          added: 12,
          removed: 0,
          binary: false,
        },
      ],
      uncommitted_files: 0,
    });
  }
  return worktreeReview(task, CLEAN_BRANCH);
}

function worktreeReview(task: Task, review: BranchReview): TaskReview {
  return {
    task,
    agent: task.assignee,
    target: {
      type: "worktrees",
      repos: [
        {
          repo: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
          repo_name: "shop-api",
          review,
        },
      ],
    },
  };
}

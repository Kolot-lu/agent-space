import type {
  Agent,
  BranchReview,
  Checkpoint,
  FileChange,
  Task,
  TaskCheckpoints,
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

function checkpoint(
  number: number,
  label: string,
  hour: number,
  minute: number,
  files: number,
  added: number,
  removed: number,
): Checkpoint {
  const now = new Date();
  const created = new Date(
    now.getFullYear(),
    now.getMonth(),
    now.getDate(),
    hour,
    minute,
    0,
  );
  return {
    number,
    label,
    created_at: Math.floor(created.getTime() / 1000),
    commit: `c${number.toString().padStart(39, "0")}`,
    head: `h${number.toString().padStart(39, "0")}`,
    files,
    added,
    removed,
  };
}

const CHECKPOINT_ITEMS: Checkpoint[] = [
  checkpoint(4, "After step 3 · validation", 13, 58, 2, 64, 9),
  checkpoint(3, "After step 2 · handlers", 12, 15, 5, 210, 18),
  checkpoint(2, "After step 1 · model + migration", 10, 40, 3, 142, 0),
  checkpoint(1, "Before work started", 10, 2, 0, 0, 0),
];

export const SAMPLE_CHECKPOINT_DIFF: FileChange[] = [
  {
    path: "crates/orders/src/validate.rs",
    added: 40,
    removed: 2,
    binary: false,
  },
  {
    path: "crates/orders/src/api/create.rs",
    added: 12,
    removed: 1,
    binary: false,
  },
];

/**
 * Fake daemon checkpoint payload for a task (worktree / empty / unavailable).
 */
export function checkpointsForTask(task: Task): TaskCheckpoints {
  if (task.assignee == null) {
    return { task: task.id, target: { type: "no_assignee" } };
  }
  if (task.id === REVIEW_TASK_INPLACE) {
    return {
      task: task.id,
      agent: task.assignee,
      target: { type: "in_place" },
    };
  }
  if (task.id === REVIEW_TASK_CP_EMPTY) {
    return {
      task: task.id,
      agent: task.assignee,
      target: { type: "worktree", list: { items: [] } },
    };
  }
  const items =
    task.id === REVIEW_TASK_CHECKPOINTS || task.id === REVIEW_TASK_CP_DONE
      ? CHECKPOINT_ITEMS
      : CHECKPOINT_ITEMS.slice(0, 2);
  const current =
    task.id === REVIEW_TASK_CHECKPOINTS || task.id === REVIEW_TASK_CP_DONE
      ? 4
      : items[0]?.number;
  return {
    task: task.id,
    agent: task.assignee,
    target: {
      type: "worktree",
      list: { items: [...items], current },
    },
  };
}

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
      type: "worktree",
      repo: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
      repo_name: "shop-api",
      review,
    },
  };
}

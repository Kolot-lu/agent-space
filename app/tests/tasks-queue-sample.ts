import type {
  MergeEntryDto,
  Overlap,
  Project,
  ProjectRepo,
  Task,
} from "../src/generated";
import { SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";
import {
  INITIAL_REVIEW_TASKS,
  REVIEW_PROJECT,
  REVIEW_TASK_CLEAN,
  REVIEW_TASK_CONFLICTS,
  REVIEW_TASK_INPLACE,
  REVIEW_TASK_TODO,
} from "./tasks-review-sample";
import { formatClockHm } from "../src/ui";

export const QUEUE_REPO_BACKEND = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa01";
export const QUEUE_REPO_FRONTEND = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa02";
export const QUEUE_REPO_DOCS = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa03";

export const QUEUE_ENTRY_CHECKING = "22222222-2222-4222-8222-222222222201";
export const QUEUE_ENTRY_QUEUED = "22222222-2222-4222-8222-222222222202";
export const QUEUE_ENTRY_SENT = "22222222-2222-4222-8222-222222222203";
export const QUEUE_ENTRY_BLOCKED = "22222222-2222-4222-8222-222222222204";
export const QUEUE_ENTRY_UPDATING = "22222222-2222-4222-8222-222222222205";
export const QUEUE_ENTRY_MERGING = "22222222-2222-4222-8222-222222222206";
export const QUEUE_ENTRY_MERGED = "22222222-2222-4222-8222-222222222207";
export const QUEUE_FAILED_RUN = "33333333-3333-4333-8333-333333333301";

const CHECKS = [{ name: "fmt", argv: ["cargo", "fmt"] }];

export const QUEUE_REPOS: ProjectRepo[] = [
  {
    id: QUEUE_REPO_BACKEND,
    name: "backend",
    path: SAMPLE_WORKSPACE_PROJECT.root,
    default_branch: "main",
    merge_checks: CHECKS,
    roles: ["backend", "tests"],
    primary: true,
  },
  {
    id: QUEUE_REPO_FRONTEND,
    name: "frontend",
    path: SAMPLE_WORKSPACE_PROJECT.root,
    default_branch: "main",
    merge_checks: CHECKS,
    roles: ["frontend"],
  },
];

export const QUEUE_PROJECT: Project = {
  ...SAMPLE_WORKSPACE_PROJECT,
  repos: QUEUE_REPOS,
};

export const QUEUE_PROJECT_NO_CHECKS: Project = {
  ...SAMPLE_WORKSPACE_PROJECT,
  repos: [
    {
      id: QUEUE_REPO_DOCS,
      name: "docs",
      path: SAMPLE_WORKSPACE_PROJECT.root,
      default_branch: "main",
    },
  ],
};

export const QUEUE_TASKS: Task[] = INITIAL_REVIEW_TASKS;

/** Local 13:47 used by the merged frontend row. */
export const QUEUE_MERGED_AT = new Date(2026, 11, 22, 13, 47, 0).getTime();

export const QUEUE_MERGED_LABEL = `Merged ${formatClockHm(QUEUE_MERGED_AT)}`;

export const QUEUE_OVERLAPS: Overlap[] = [
  {
    task_a: REVIEW_TASK_CLEAN,
    task_b: REVIEW_TASK_INPLACE,
    paths: ["crates/catalog/src/search.rs"],
  },
];

export function emptyQueueTasks(): Task[] {
  return INITIAL_REVIEW_TASKS.filter((task) => task.status.type !== "review");
}

export function populatedQueue(): MergeEntryDto[] {
  return [
    queueEntry(QUEUE_ENTRY_CHECKING, REVIEW_TASK_CLEAN, QUEUE_REPO_BACKEND, "backend", {
      type: "checking",
      done: 2,
      total: 3,
    }, 1, "kas/backend/search"),
    queueEntry(QUEUE_ENTRY_QUEUED, REVIEW_TASK_TODO, QUEUE_REPO_BACKEND, "backend", {
      type: "queued",
    }, 2, "kas/backend/orders"),
    queueEntry(QUEUE_ENTRY_SENT, REVIEW_TASK_CONFLICTS, QUEUE_REPO_BACKEND, "backend", {
      type: "sent_back",
      reason: { type: "conflicts", files: ["crates/orders/src/api/create.rs"] },
    }, 3, "kas/tests/contract"),
    queueEntry(QUEUE_ENTRY_MERGED, REVIEW_TASK_CLEAN, QUEUE_REPO_FRONTEND, "frontend", {
      type: "merged",
    }, 1, "kas/frontend/cart", QUEUE_MERGED_AT),
    queueEntry(QUEUE_ENTRY_BLOCKED, REVIEW_TASK_TODO, QUEUE_REPO_FRONTEND, "frontend", {
      type: "blocked",
      reason: { type: "check_failed", check: "fmt", run: QUEUE_FAILED_RUN },
    }, 2, "kas/frontend/checkout"),
  ];
}

export function failedQueue(): MergeEntryDto[] {
  return [
    queueEntry(QUEUE_ENTRY_BLOCKED, REVIEW_TASK_CLEAN, QUEUE_REPO_BACKEND, "backend", {
      type: "blocked",
      reason: { type: "check_failed", check: "fmt", run: QUEUE_FAILED_RUN },
    }, 1, "kas/backend/search"),
  ];
}

export function updatingQueue(): MergeEntryDto[] {
  return [
    queueEntry(QUEUE_ENTRY_CHECKING, REVIEW_TASK_CLEAN, QUEUE_REPO_BACKEND, "backend", {
      type: "updating",
    }, 1, "kas/backend/search"),
    queueEntry(QUEUE_ENTRY_MERGING, REVIEW_TASK_TODO, QUEUE_REPO_FRONTEND, "frontend", {
      type: "advancing",
    }, 1, "kas/frontend/cart"),
  ];
}

function queueEntry(
  id: string,
  task: string,
  repo: string,
  repoName: string,
  step: MergeEntryDto["step"],
  queuedAt: number,
  branch: string,
  updatedAt = queuedAt,
): MergeEntryDto {
  return {
    id,
    project: REVIEW_PROJECT,
    task,
    repo,
    repo_name: repoName,
    branch,
    target: "main",
    step,
    attempts: 0,
    queued_at: queuedAt,
    updated_at: updatedAt,
  };
}

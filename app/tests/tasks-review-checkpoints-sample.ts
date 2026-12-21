import type {
  Checkpoint,
  FileChange,
  Task,
  TaskCheckpoints,
} from "../src/generated";
import {
  REVIEW_TASK_CHECKPOINTS,
  REVIEW_TASK_CP_DONE,
  REVIEW_TASK_CP_EMPTY,
  REVIEW_TASK_INPLACE,
} from "./tasks-review-sample";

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
      target: {
        type: "worktrees",
        repos: [
          {
            repo: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
            repo_name: "shop-api",
            list: { items: [] },
          },
        ],
      },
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
      type: "worktrees",
      repos: [
        {
          repo: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
          repo_name: "shop-api",
          list: { items: [...items], current },
        },
      ],
    },
  };
}

import type { Task, TaskStatus } from "../../generated";

export type TaskColumnId =
  | "todo"
  | "in_progress"
  | "review"
  | "done"
  | "blocked"
  | "cancelled";

export type TaskColumn = {
  readonly id: TaskColumnId;
  readonly title: string;
  readonly tasks: readonly Task[];
};

const COLUMN_TITLES: Readonly<Record<TaskColumnId, string>> = {
  todo: "Todo",
  in_progress: "In progress",
  review: "Review",
  done: "Done",
  blocked: "Blocked",
  cancelled: "Cancelled",
};

const ALWAYS_VISIBLE: readonly TaskColumnId[] = [
  "todo",
  "in_progress",
  "review",
  "done",
];

/**
 * Groups tasks into board columns. Blocked and Cancelled appear only when non-empty.
 */
export function groupTasksByStatus(tasks: readonly Task[]): TaskColumn[] {
  const buckets: Record<TaskColumnId, Task[]> = {
    todo: [],
    in_progress: [],
    review: [],
    done: [],
    blocked: [],
    cancelled: [],
  };
  for (const task of tasks) {
    buckets[columnIdForStatus(task.status)].push(task);
  }
  const columns: TaskColumn[] = ALWAYS_VISIBLE.map((id) => ({
    id,
    title: COLUMN_TITLES[id],
    tasks: buckets[id],
  }));
  if (buckets.blocked.length > 0) {
    columns.push({
      id: "blocked",
      title: COLUMN_TITLES.blocked,
      tasks: buckets.blocked,
    });
  }
  if (buckets.cancelled.length > 0) {
    columns.push({
      id: "cancelled",
      title: COLUMN_TITLES.cancelled,
      tasks: buckets.cancelled,
    });
  }
  return columns;
}

/**
 * Inserts or replaces a task by id, preserving relative order for others.
 */
export function upsertTask(
  tasks: readonly Task[],
  updated: Task,
): Task[] {
  const without = tasks.filter((t) => t.id !== updated.id);
  const index = tasks.findIndex((t) => t.id === updated.id);
  if (index < 0) {
    return [...without, updated];
  }
  const next = [...without];
  next.splice(index, 0, updated);
  return next;
}

/**
 * Counts tasks that are neither done nor cancelled (for the sidebar badge).
 */
export function countOpenTasks(tasks: readonly Task[]): number {
  let count = 0;
  for (const task of tasks) {
    if (task.status.type !== "done" && task.status.type !== "cancelled") {
      count += 1;
    }
  }
  return count;
}

function columnIdForStatus(status: TaskStatus): TaskColumnId {
  switch (status.type) {
    case "todo":
      return "todo";
    case "in_progress":
      return "in_progress";
    case "review":
      return "review";
    case "done":
      return "done";
    case "blocked":
      return "blocked";
    case "cancelled":
      return "cancelled";
    default: {
      const _exhaustive: never = status;
      return _exhaustive;
    }
  }
}

import type { TaskStatus } from "../../generated";
import type { StatusKind } from "../../ui";

/**
 * Maps a wire {@link TaskStatus} to a Badge {@link StatusKind}.
 */
export function taskStatusKind(status: TaskStatus): StatusKind {
  switch (status.type) {
    case "todo":
      return "todo";
    case "in_progress":
      return "running";
    case "review":
      return "review";
    case "done":
      return "done";
    case "blocked":
      return "failed";
    case "cancelled":
      return "idle";
    default: {
      const _exhaustive: never = status;
      return _exhaustive;
    }
  }
}

/**
 * Human label for a task status (board / detail header).
 */
export function taskStatusLabel(status: TaskStatus): string {
  switch (status.type) {
    case "todo":
      return "Todo";
    case "in_progress":
      return "In progress";
    case "review":
      return "Review";
    case "done":
      return "Done";
    case "blocked":
      return "Blocked";
    case "cancelled":
      return "Cancelled";
    default: {
      const _exhaustive: never = status;
      return _exhaustive;
    }
  }
}

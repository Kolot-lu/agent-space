import type { Task } from "../../generated";

/**
 * Stable fingerprint so a live `task_saved` invalidates the review cache.
 */
export function taskFingerprint(task: Task): string {
  return [
    task.id,
    task.status.type,
    task.summary ?? "",
    String(task.active_ms),
    task.title,
  ].join("|");
}

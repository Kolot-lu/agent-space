import type {
  ModelChoice,
  ProjectId,
  ReviewerPolicyDto,
  TaskId,
  TaskReviewRecordDto,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Stored reviewer policy for a project (`get_reviewer_policy`).
 */
export async function getReviewerPolicy(
  client: DaemonClient,
  project: ProjectId,
): Promise<ReviewerPolicyDto> {
  const outcome = await client.request({
    type: "get_reviewer_policy",
    project,
  });
  return expectOutput(outcome, "reviewer_policy", "get_reviewer_policy").policy;
}

/**
 * Replaces the reviewer policy (`set_reviewer_policy`).
 * Omitting `choice` stores suggestion (no pinned model).
 */
export async function setReviewerPolicy(
  client: DaemonClient,
  project: ProjectId,
  enabled: boolean,
  choice?: ModelChoice,
): Promise<void> {
  const outcome = await client.request({
    type: "set_reviewer_policy",
    project,
    enabled,
    ...(choice != null ? { choice } : {}),
  });
  expectOutput(outcome, "done", "set_reviewer_policy");
}

/**
 * Reviews of a task, oldest first (`list_task_reviews`).
 */
export async function listTaskReviews(
  client: DaemonClient,
  project: ProjectId,
  task: TaskId,
): Promise<TaskReviewRecordDto[]> {
  const outcome = await client.request({
    type: "list_task_reviews",
    project,
    task,
  });
  return expectOutput(outcome, "task_reviews", "list_task_reviews").reviews;
}

export type TaskReviewChangedHandler = (
  project: ProjectId,
  task: TaskId,
) => void;

/**
 * Subscribes to `task_review_changed`. Returns an unsubscribe function.
 */
export function onTaskReviewChanged(
  client: DaemonClient,
  handler: TaskReviewChangedHandler,
): () => void {
  return client.subscribe((event) => {
    if (event.type === "task_review_changed") {
      handler(event.project, event.task);
    }
  });
}

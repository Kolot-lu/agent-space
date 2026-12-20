import type {
  ApproveOutcome,
  ProjectId,
  Task,
  TaskId,
  TaskReview,
  TaskTimeline,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Lists tasks for a project (`list_tasks`).
 */
export async function listTasks(
  client: DaemonClient,
  project: ProjectId,
): Promise<Task[]> {
  const outcome = await client.request({ type: "list_tasks", project });
  return expectOutput(outcome, "tasks", "list_tasks").tasks;
}

/**
 * Loads the assembled timeline of a task (`get_task_timeline`).
 */
export async function getTaskTimeline(
  client: DaemonClient,
  task: TaskId,
): Promise<TaskTimeline> {
  const outcome = await client.request({ type: "get_task_timeline", task });
  return expectOutput(outcome, "task_timeline", "get_task_timeline").timeline;
}

/**
 * Loads review details for a task (`get_task_review`).
 */
export async function getTaskReview(
  client: DaemonClient,
  task: TaskId,
): Promise<TaskReview> {
  const outcome = await client.request({ type: "get_task_review", task });
  return expectOutput(outcome, "task_review", "get_task_review").review;
}

/**
 * Approves a task in Review (`approve_task`).
 */
export async function approveTask(
  client: DaemonClient,
  task: TaskId,
): Promise<ApproveOutcome> {
  const outcome = await client.request({ type: "approve_task", task });
  return expectOutput(outcome, "approve_outcome", "approve_task").outcome;
}

/**
 * Sends a Review task back with a comment (`send_back_task`).
 */
export async function sendBackTask(
  client: DaemonClient,
  task: TaskId,
  comment: string,
): Promise<Task> {
  const outcome = await client.request({
    type: "send_back_task",
    task,
    comment,
  });
  return expectOutput(outcome, "task", "send_back_task").task;
}

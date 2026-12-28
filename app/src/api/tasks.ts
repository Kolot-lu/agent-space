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
 * Changes a task's title, description or both (`edit_task`). A field left out stays.
 */
export async function editTask(
  client: DaemonClient,
  task: TaskId,
  text: { readonly title?: string; readonly description?: string },
): Promise<Task> {
  const outcome = await client.request({ type: "edit_task", task, ...text });
  return expectOutput(outcome, "task", "edit_task").task;
}

/**
 * Gives a task up, with an optional reason (`cancel_task`).
 */
export async function cancelTask(
  client: DaemonClient,
  task: TaskId,
  reason?: string,
): Promise<Task> {
  const outcome = await client.request({ type: "cancel_task", task, reason });
  return expectOutput(outcome, "task", "cancel_task").task;
}

/**
 * Brings a cancelled task back, without an assignee (`reopen_task`).
 */
export async function reopenTask(client: DaemonClient, task: TaskId): Promise<Task> {
  const outcome = await client.request({ type: "reopen_task", task });
  return expectOutput(outcome, "task", "reopen_task").task;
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

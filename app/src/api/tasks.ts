import type { ProjectId, Task } from "../generated";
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

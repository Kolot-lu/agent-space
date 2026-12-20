import type {
  ProjectId,
  TaskContextView,
  TaskId,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

export type { TaskContextView };

/**
 * Loads the assignment snapshot (`live: false`) or a fresh pack (`live: true`).
 * Returns `null` when there is no snapshot yet and `live` is false.
 */
export async function getTaskContext(
  client: DaemonClient,
  params: {
    readonly projectId: ProjectId;
    readonly taskId: TaskId;
    readonly live: boolean;
  },
): Promise<TaskContextView | null> {
  const outcome = await client.request({
    type: "get_task_context",
    project_id: params.projectId,
    task_id: params.taskId,
    live: params.live,
  });
  return expectOutput(outcome, "task_context", "get_task_context").context ?? null;
}

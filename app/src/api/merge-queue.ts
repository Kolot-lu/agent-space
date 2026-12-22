import type {
  Event,
  MergeCheckDto,
  MergeEntryDto,
  ProjectId,
  ProjectRepo,
  RepoId,
  TaskId,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Merge-queue entries for a project (`get_merge_queue`).
 */
export async function getMergeQueue(
  client: DaemonClient,
  project: ProjectId,
): Promise<MergeEntryDto[]> {
  const outcome = await client.request({ type: "get_merge_queue", project });
  return expectOutput(outcome, "merge_queue", "get_merge_queue").entries;
}

/**
 * Cancels a task's merge-queue entries (`cancel_merge`).
 */
export async function cancelMerge(
  client: DaemonClient,
  task: TaskId,
): Promise<void> {
  const outcome = await client.request({ type: "cancel_merge", task });
  expectOutput(outcome, "done", "cancel_merge");
}

/**
 * Retries a blocked merge-queue entry (`retry_merge`).
 */
export async function retryMerge(
  client: DaemonClient,
  entry: MergeEntryDto["id"],
): Promise<MergeEntryDto> {
  const outcome = await client.request({ type: "retry_merge", entry });
  return expectOutput(outcome, "merge_entry", "retry_merge").entry;
}

/**
 * Replaces a repository's merge checks (`set_merge_checks`).
 */
export async function setMergeChecks(
  client: DaemonClient,
  project: ProjectId,
  repo: RepoId,
  checks: MergeCheckDto[],
): Promise<ProjectRepo> {
  const outcome = await client.request({
    type: "set_merge_checks",
    project,
    repo,
    checks,
  });
  return expectOutput(outcome, "repo", "set_merge_checks").repo;
}

export type MergeQueueChangedHandler = (
  project: ProjectId,
  entry: MergeEntryDto,
) => void;

/**
 * Subscribes to `merge_queue_changed`. Returns an unsubscribe function.
 */
export function onMergeQueueChanged(
  client: DaemonClient,
  handler: MergeQueueChangedHandler,
): () => void {
  return client.subscribe((event: Event) => {
    if (event.type === "merge_queue_changed") {
      handler(event.project, event.entry);
    }
  });
}

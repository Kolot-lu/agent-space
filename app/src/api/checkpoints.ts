import type {
  Checkpoint,
  FileChange,
  RollbackOutcome,
  TaskCheckpoints,
  TaskId,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Lists checkpoints for a task (`list_checkpoints`).
 */
export async function listCheckpoints(
  client: DaemonClient,
  task: TaskId,
): Promise<TaskCheckpoints> {
  const outcome = await client.request({ type: "list_checkpoints", task });
  return expectOutput(outcome, "task_checkpoints", "list_checkpoints")
    .checkpoints;
}

/**
 * Creates a labelled checkpoint (`create_checkpoint`).
 */
export async function createCheckpoint(
  client: DaemonClient,
  task: TaskId,
  label: string,
): Promise<Checkpoint> {
  const outcome = await client.request({
    type: "create_checkpoint",
    task,
    label,
  });
  return expectOutput(outcome, "checkpoint", "create_checkpoint").checkpoint;
}

/**
 * Diff of a checkpoint against the current worktree (`checkpoint_diff`).
 */
export async function checkpointDiff(
  client: DaemonClient,
  task: TaskId,
  number: number,
): Promise<FileChange[]> {
  const outcome = await client.request({
    type: "checkpoint_diff",
    task,
    number,
  });
  return expectOutput(outcome, "file_changes", "checkpoint_diff").files;
}

/**
 * Rolls the worktree back to a checkpoint (`rollback_checkpoint`).
 */
export async function rollbackCheckpoint(
  client: DaemonClient,
  task: TaskId,
  number: number,
): Promise<RollbackOutcome> {
  const outcome = await client.request({
    type: "rollback_checkpoint",
    task,
    number,
  });
  return expectOutput(outcome, "rollback_outcome", "rollback_checkpoint")
    .outcome;
}

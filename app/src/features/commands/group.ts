import type { CommandRun, CommandStatus } from "../../generated";

export const FINISHED_LIMIT = 20;

export type CommandGroups = {
  readonly queued: CommandRun[];
  readonly running: CommandRun[];
  readonly finished: CommandRun[];
};

/**
 * True when the status is a finished terminal state.
 */
export function isFinishedStatus(status: CommandStatus): boolean {
  return (
    status.type === "exited" ||
    status.type === "failed" ||
    status.type === "killed" ||
    status.type === "cancelled"
  );
}

/**
 * Splits runs into queued (by position), running, and finished (newest first).
 */
export function groupCommands(runs: readonly CommandRun[]): CommandGroups {
  const queued: CommandRun[] = [];
  const running: CommandRun[] = [];
  const finished: CommandRun[] = [];
  for (const run of runs) {
    switch (run.status.type) {
      case "queued":
        queued.push(run);
        break;
      case "running":
        running.push(run);
        break;
      case "exited":
      case "failed":
      case "killed":
      case "cancelled":
        finished.push(run);
        break;
      default: {
        const _exhaustive: never = run.status;
        void _exhaustive;
      }
    }
  }
  queued.sort((a, b) => {
    const pa = a.status.type === "queued" ? a.status.position : 0;
    const pb = b.status.type === "queued" ? b.status.position : 0;
    return pa - pb;
  });
  finished.sort((a, b) => finishedAt(b) - finishedAt(a));
  return {
    queued,
    running,
    finished: finished.slice(0, FINISHED_LIMIT),
  };
}

/**
 * Inserts or replaces a run by id; keeps at most {@link FINISHED_LIMIT} finished.
 */
export function upsertCommandRun(
  runs: readonly CommandRun[],
  updated: CommandRun,
): CommandRun[] {
  const without = runs.filter((run) => run.id !== updated.id);
  const next = [...without, updated];
  return trimFinished(next);
}

/**
 * Drops older finished runs beyond {@link FINISHED_LIMIT}.
 */
export function trimFinished(runs: readonly CommandRun[]): CommandRun[] {
  const active: CommandRun[] = [];
  const finished: CommandRun[] = [];
  for (const run of runs) {
    if (isFinishedStatus(run.status)) {
      finished.push(run);
    } else {
      active.push(run);
    }
  }
  finished.sort((a, b) => finishedAt(b) - finishedAt(a));
  return [...active, ...finished.slice(0, FINISHED_LIMIT)];
}

function finishedAt(run: CommandRun): number {
  return run.finished_at ?? run.started_at ?? run.queued_at;
}

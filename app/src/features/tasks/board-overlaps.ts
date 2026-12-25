import { cleanup, effect, signal } from "nsh";
import { getOverlaps, onOverlapsChanged, type DaemonClient } from "../../api";
import type { Overlap, ProjectId, Task } from "../../generated";

export type BoardOverlaps = {
  readonly overlaps: () => readonly Overlap[];
};

/**
 * Loads project overlaps with the board and refetches on change or column moves.
 */
export function bindBoardOverlaps(options: {
  readonly client: DaemonClient;
  readonly tasks: () => readonly Task[] | null;
}): BoardOverlaps {
  const overlaps = signal<readonly Overlap[]>([]);
  let generation = 0;
  let projectId: ProjectId | null = null;
  let columnKey = "";

  async function load(project: ProjectId): Promise<void> {
    const gen = ++generation;
    try {
      const next = await getOverlaps(options.client, project);
      if (gen === generation) {
        overlaps.set(next);
      }
    } catch {
      // Keep the last successful snapshot when a refetch fails.
    }
  }

  const unsubscribe = onOverlapsChanged(options.client, (changed) => {
    if (projectId != null && changed === projectId) {
      void load(projectId);
    }
  });
  cleanup(unsubscribe);

  effect(() => {
    const tasks = options.tasks();
    if (tasks == null) {
      return;
    }
    const nextProject = tasks[0]?.project_id ?? null;
    const nextKey = columnFingerprint(tasks);
    if (nextProject == null) {
      projectId = null;
      columnKey = nextKey;
      // Written after this run: the effect must not write a signal itself.
      queueMicrotask(() => overlaps.set([]));
      return;
    }
    if (nextProject !== projectId || nextKey !== columnKey) {
      projectId = nextProject;
      columnKey = nextKey;
      void load(nextProject);
    }
  });

  return { overlaps };
}

function columnFingerprint(tasks: readonly Task[]): string {
  return tasks
    .map((task) => `${task.id}:${task.status.type}`)
    .sort()
    .join("|");
}

import {
  getMemoryStatus,
  getResources,
  getSemanticSearch,
  onMemoryChanged,
  onMemoryIndexProgress,
  onResourcesChanged,
  onSemanticSearchChanged,
  type DaemonClient,
} from "../../api";
import type {
  BackgroundGate,
  IndexPace,
  MemoryStatus,
  ProjectId,
  SemanticSearchStatus,
} from "../../generated";

const DOWNLOAD_POLL_MS = 1_000;

export type SemanticSync = {
  bind: (client: DaemonClient) => void;
  startPoll: (refresh: () => Promise<void>) => void;
  stopPoll: () => void;
  dispose: () => void;
};

/**
 * Live subscriptions and download polling for the semantic-search controller.
 */
export function createSemanticSync(options: {
  readonly getProjectId: () => ProjectId | null;
  readonly memory: () => MemoryStatus | null;
  readonly setMemory: (next: MemoryStatus) => void;
  readonly setGate: (gate: BackgroundGate) => void;
  readonly setPace: (pace: IndexPace) => void;
  readonly applySnapshot: (next: SemanticSearchStatus) => void;
  readonly reload: () => Promise<void>;
  /** Every progress event, also of other projects. */
  readonly noteProgress: (project: ProjectId) => void;
}): SemanticSync {
  let unsubs: Array<() => void> = [];
  let pollTimer: ReturnType<typeof setInterval> | null = null;

  function bind(client: DaemonClient): void {
    if (unsubs.length > 0) {
      return;
    }
    unsubs = [
      onMemoryIndexProgress(client, (progress) => {
        options.noteProgress(progress.project);
        const projectId = options.getProjectId();
        if (projectId == null || progress.project !== projectId) {
          return;
        }
        const current = options.memory();
        if (current == null) {
          return;
        }
        options.setMemory({
          ...current,
          vectors_embedded: progress.embedded,
          vectors_total: progress.total,
        });
      }),
      onMemoryChanged(client, (project) => {
        if (project === options.getProjectId()) {
          void options.reload();
        }
      }),
      onResourcesChanged(client, (view) => {
        options.setGate(view.background);
        options.setPace(view.index_pace);
      }),
      onSemanticSearchChanged(client, options.applySnapshot),
    ];
  }

  function startPoll(refresh: () => Promise<void>): void {
    if (pollTimer != null) {
      return;
    }
    pollTimer = setInterval(() => {
      void refresh();
    }, DOWNLOAD_POLL_MS);
  }

  function stopPoll(): void {
    if (pollTimer != null) {
      clearInterval(pollTimer);
      pollTimer = null;
    }
  }

  function dispose(): void {
    stopPoll();
    for (const unsub of unsubs) {
      unsub();
    }
    unsubs = [];
  }

  return { bind, startPoll, stopPoll, dispose };
}

/** Loads memory, switch and resource gate in one round. */
export async function loadSemanticSnapshot(
  client: DaemonClient,
  projectId: ProjectId | null,
): Promise<{
  readonly memory: MemoryStatus | null;
  readonly snapshot: SemanticSearchStatus | null;
  readonly gate: BackgroundGate;
  readonly pace: IndexPace;
}> {
  const [memory, snapshot, resources] = await Promise.all([
    projectId != null
      ? getMemoryStatus(client, projectId)
      : Promise.resolve(null),
    getSemanticSearch(client),
    getResources(client),
  ]);
  return {
    memory,
    snapshot,
    gate: resources.background,
    pace: resources.index_pace,
  };
}

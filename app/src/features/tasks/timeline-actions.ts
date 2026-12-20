import type { DaemonClient } from "../../api";
import { getTaskTimeline } from "../../api";
import type { Task, TaskTimeline } from "../../generated";
import { loadTabIfNeeded } from "./tab-load";

type SignalBox<T> = { (): T; set(v: T): void };

export type TimelineLoadSignals = {
  readonly timeline: SignalBox<TaskTimeline | null>;
  readonly loading: SignalBox<boolean>;
  readonly error: SignalBox<string | null>;
  readonly loadedFingerprint: SignalBox<string | null>;
};

export type TimelineFetchOptions = {
  readonly force?: boolean;
  readonly fingerprint: string;
  readonly active: boolean;
};

/**
 * Loads the task timeline when the Timeline tab is open.
 */
export async function loadTimelineIfNeeded(
  client: DaemonClient,
  task: Task,
  signals: TimelineLoadSignals,
  options: TimelineFetchOptions,
): Promise<void> {
  await loadTabIfNeeded(
    {
      data: signals.timeline,
      loading: signals.loading,
      error: signals.error,
      loadedFingerprint: signals.loadedFingerprint,
    },
    { ...options, holdError: true },
    () => getTaskTimeline(client, task.id),
  );
}

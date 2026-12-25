import { effect, signal } from "nsh";
import {
  errorMessage,
  getTaskContext,
  type DaemonClient,
} from "../../api";
import type { Agent, Task, TaskContextView } from "../../generated";
import { TaskDetailContext } from "./task-detail-context-view";

export type TaskDetailContextHostProps = {
  readonly task: Task;
  readonly client: DaemonClient;
  readonly agents: readonly Agent[];
  readonly active: boolean;
  readonly onOpenRules: () => void;
};

/**
 * Owns context tab state: snapshot load, live rebuild, reload on task change.
 */
export function TaskDetailContextHost(props: TaskDetailContextHostProps) {
  const view = signal<TaskContextView | null>(null);
  const missingSnapshot = signal(false);
  const loading = signal(false);
  const liveLoading = signal(false);
  const error = signal<string | null>(null);
  let boundId: string | null = null;
  let wasActive = false;
  let requestSeq = 0;

  function reset(): void {
    view.set(null);
    missingSnapshot.set(false);
    loading.set(false);
    liveLoading.set(false);
    error.set(null);
  }

  async function load(live: boolean): Promise<void> {
    const task = props.task;
    const seq = ++requestSeq;
    if (live) {
      liveLoading.set(true);
    } else {
      loading.set(true);
    }
    error.set(null);
    try {
      const next = await getTaskContext(props.client, {
        projectId: task.project_id,
        taskId: task.id,
        live,
      });
      if (seq !== requestSeq || props.task.id !== task.id) {
        return;
      }
      view.set(next);
      missingSnapshot.set(!live && next == null);
    } catch (err) {
      if (seq !== requestSeq || props.task.id !== task.id) {
        return;
      }
      error.set(errorMessage(err));
      view.set(null);
      missingSnapshot.set(false);
    } finally {
      if (seq === requestSeq) {
        loading.set(false);
        liveLoading.set(false);
      }
    }
  }

  effect(() => {
    const task = props.task;
    const active = props.active;
    // The load decides from these; reading them keeps the effect subscribed.
    view();
    missingSnapshot();
    loading();
    liveLoading();
    error();
    // Writes land after this run: the effect must not write signals itself.
    queueMicrotask(() => {
      if (boundId !== task.id) {
        boundId = task.id;
        reset();
      }
      if (!active) {
        wasActive = false;
        return;
      }
      if (!wasActive && error() != null) {
        error.set(null);
      }
      wasActive = true;
      if (view() != null || missingSnapshot() || loading() || liveLoading()) {
        return;
      }
      if (error() != null) {
        return;
      }
      void load(false);
    });
  });

  return (
    <TaskDetailContext
      loading={loading() && view() == null}
      liveLoading={liveLoading()}
      error={error()}
      view={view()}
      missingSnapshot={missingSnapshot()}
      agents={props.agents}
      nowMs={Date.now()}
      onShowNow={() => {
        void load(true);
      }}
      onOpenRules={props.onOpenRules}
    />
  );
}

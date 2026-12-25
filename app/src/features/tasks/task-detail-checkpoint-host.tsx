import { effect, signal } from "nsh";
import type { DaemonClient } from "../../api";
import type {
  FileChange,
  RollbackOutcome,
  Task,
  TaskCheckpoints,
  TaskStatus,
} from "../../generated";
import {
  DEFAULT_CHECKPOINT_LABEL,
  loadCheckpointsIfNeeded,
  runCheckpointDiff,
  runCreateCheckpoint,
  runRollbackCheckpoint,
} from "./checkpoint-actions";
import { TaskDetailCheckpoints } from "./task-detail-checkpoints";

export type TaskDetailCheckpointHostProps = {
  readonly task: Task;
  readonly client: DaemonClient;
  readonly agentName: string;
  readonly active: boolean;
  readonly fingerprint: string;
  readonly status: TaskStatus;
};

/**
 * Owns checkpoint tab state: load, save, diff, rollback.
 */
export function TaskDetailCheckpointHost(
  props: TaskDetailCheckpointHostProps,
) {
  const checkpoints = signal<TaskCheckpoints | null>(null);
  const loading = signal(false);
  const error = signal<string | null>(null);
  const loadedFingerprint = signal<string | null>(null);
  const busy = signal(false);
  const label = signal(DEFAULT_CHECKPOINT_LABEL);
  const labelError = signal<string | null>(null);
  const outcome = signal<RollbackOutcome | null>(null);
  const confirmingNumber = signal<number | null>(null);
  const openDiffNumber = signal<number | null>(null);
  const diffFiles = signal<FileChange[] | null>(null);
  const diffLoading = signal(false);
  const diffCache = signal<Map<number, FileChange[]>>(new Map());
  let boundId: string | null = null;
  const signals = {
    checkpoints,
    loading,
    error,
    loadedFingerprint,
  };

  function reset(): void {
    checkpoints.set(null);
    error.set(null);
    loadedFingerprint.set(null);
    busy.set(false);
    label.set(DEFAULT_CHECKPOINT_LABEL);
    labelError.set(null);
    outcome.set(null);
    confirmingNumber.set(null);
    openDiffNumber.set(null);
    diffFiles.set(null);
    diffLoading.set(false);
    diffCache.set(new Map());
  }

  function refetch(force: boolean): Promise<void> {
    return loadCheckpointsIfNeeded(props.client, props.task, signals, {
      force,
      fingerprint: props.fingerprint,
      active: props.active,
    });
  }

  effect(() => {
    const task = props.task;
    const print = props.fingerprint;
    const active = props.active;
    // The load decides from these; reading them keeps the effect subscribed.
    loadedFingerprint();
    signals.checkpoints();
    // Writes land after this run: the effect must not write signals itself.
    queueMicrotask(() => {
      if (boundId !== task.id) {
        boundId = task.id;
        reset();
      } else if (loadedFingerprint() != null && loadedFingerprint() !== print) {
        loadedFingerprint.set(null);
      }
      void loadCheckpointsIfNeeded(props.client, task, signals, {
        fingerprint: print,
        active,
      });
    });
  });

  async function toggleDiff(number: number): Promise<void> {
    if (openDiffNumber() === number) {
      openDiffNumber.set(null);
      diffFiles.set(null);
      return;
    }
    const cached = diffCache().get(number);
    if (cached != null) {
      openDiffNumber.set(number);
      diffFiles.set(cached);
      return;
    }
    openDiffNumber.set(number);
    diffFiles.set(null);
    const files = await runCheckpointDiff(props.client, props.task, number, {
      busy: diffLoading,
      error,
    });
    if (files == null) {
      openDiffNumber.set(null);
      return;
    }
    const next = new Map(diffCache());
    next.set(number, files);
    diffCache.set(next);
    diffFiles.set(files);
  }

  return (
    <TaskDetailCheckpoints
      status={props.status}
      agentName={props.agentName}
      loading={loading()}
      error={error()}
      data={checkpoints()}
      outcome={outcome()}
      busy={busy()}
      label={label()}
      labelError={labelError()}
      onLabelChange={(value) => {
        label.set(value);
        labelError.set(null);
      }}
      onSave={() =>
        void runCreateCheckpoint(
          props.client,
          props.task,
          label(),
          { busy, error, labelError },
          async () => {
            diffCache.set(new Map());
            openDiffNumber.set(null);
            diffFiles.set(null);
            await refetch(true);
          },
        )
      }
      onDiff={(number) => void toggleDiff(number)}
      onAskRollback={(number) => confirmingNumber.set(number)}
      onCancelRollback={() => confirmingNumber.set(null)}
      onConfirmRollback={() => {
        const number = confirmingNumber();
        if (number == null) {
          return;
        }
        void runRollbackCheckpoint(
          props.client,
          props.task,
          number,
          { busy, error, outcome },
          async () => {
            confirmingNumber.set(null);
            diffCache.set(new Map());
            openDiffNumber.set(null);
            diffFiles.set(null);
            await refetch(true);
          },
        );
      }}
      confirmingNumber={confirmingNumber()}
      openDiffNumber={openDiffNumber()}
      diffFiles={diffFiles()}
      diffLoading={diffLoading()}
    />
  );
}

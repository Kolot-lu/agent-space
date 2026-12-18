import type { DaemonClient } from "../../api";
import {
  checkpointDiff,
  createCheckpoint,
  errorMessage,
  listCheckpoints,
  rollbackCheckpoint,
} from "../../api";
import type {
  Checkpoint,
  FileChange,
  RollbackOutcome,
  Task,
  TaskCheckpoints,
} from "../../generated";

export const CHECKPOINT_LABEL_MAX = 200;
export const DEFAULT_CHECKPOINT_LABEL = "Manual checkpoint";

type SignalBox<T> = { (): T; set(v: T): void };

export type CheckpointLoadSignals = {
  readonly checkpoints: SignalBox<TaskCheckpoints | null>;
  readonly loading: SignalBox<boolean>;
  readonly error: SignalBox<string | null>;
  readonly loadedFingerprint: SignalBox<string | null>;
};

export type CheckpointFetchOptions = {
  readonly force?: boolean;
  readonly fingerprint: string;
  /** When false, skip the fetch (tab not visible). */
  readonly active: boolean;
};

type BusyError = {
  readonly busy: SignalBox<boolean>;
  readonly error: SignalBox<string | null>;
};

/**
 * Loads checkpoints when the Checkpoints tab is open.
 * Pass `force` after create / rollback; fingerprint changes also refetch.
 */
export async function loadCheckpointsIfNeeded(
  client: DaemonClient,
  task: Task,
  signals: CheckpointLoadSignals,
  options: CheckpointFetchOptions,
): Promise<void> {
  if (!options.active) {
    return;
  }
  const cached = signals.loadedFingerprint();
  if (
    !options.force &&
    cached === options.fingerprint &&
    signals.checkpoints() != null
  ) {
    return;
  }
  if (signals.loading()) {
    return;
  }
  signals.loading.set(true);
  signals.error.set(null);
  try {
    signals.checkpoints.set(await listCheckpoints(client, task.id));
    signals.loadedFingerprint.set(options.fingerprint);
  } catch (err) {
    signals.error.set(errorMessage(err));
    signals.checkpoints.set(null);
    signals.loadedFingerprint.set(null);
  } finally {
    signals.loading.set(false);
  }
}

/**
 * Creates a checkpoint after validating the label length.
 */
export async function runCreateCheckpoint(
  client: DaemonClient,
  task: Task,
  label: string,
  signals: BusyError & {
    readonly labelError: SignalBox<string | null>;
  },
  refetch: () => Promise<void>,
): Promise<Checkpoint | null> {
  const trimmed = label.trim();
  if (trimmed.length === 0) {
    signals.labelError.set("Add a label before saving.");
    return null;
  }
  if (trimmed.length > CHECKPOINT_LABEL_MAX) {
    signals.labelError.set(
      `Label must be at most ${CHECKPOINT_LABEL_MAX} characters.`,
    );
    return null;
  }
  return withBusy(signals, async () => {
    signals.labelError.set(null);
    const created = await createCheckpoint(client, task.id, trimmed);
    await refetch();
    return created;
  });
}

/**
 * Loads the diff for one checkpoint number.
 */
export async function runCheckpointDiff(
  client: DaemonClient,
  task: Task,
  number: number,
  signals: BusyError,
): Promise<FileChange[] | null> {
  return withBusy(signals, () => checkpointDiff(client, task.id, number));
}

/**
 * Confirms and runs rollback, then refetches the list.
 */
export async function runRollbackCheckpoint(
  client: DaemonClient,
  task: Task,
  number: number,
  signals: BusyError & {
    readonly outcome: SignalBox<RollbackOutcome | null>;
  },
  refetch: () => Promise<void>,
): Promise<void> {
  await withBusy(signals, async () => {
    signals.outcome.set(await rollbackCheckpoint(client, task.id, number));
    await refetch();
  });
}

async function withBusy<T>(
  signals: BusyError,
  run: () => Promise<T>,
): Promise<T | null> {
  if (signals.busy()) {
    return null;
  }
  signals.busy.set(true);
  signals.error.set(null);
  try {
    return await run();
  } catch (err) {
    signals.error.set(errorMessage(err));
    return null;
  } finally {
    signals.busy.set(false);
  }
}

import { untracked } from "nsh";
import { afterReactiveRun } from "../../ui/after-run";
import { errorMessage } from "../../api";

type SignalBox<T> = { (): T; set(v: T): void };

export type TabLoadSignals<T> = {
  readonly data: SignalBox<T | null>;
  readonly loading: SignalBox<boolean>;
  readonly error: SignalBox<string | null>;
  readonly loadedFingerprint: SignalBox<string | null>;
};

export type TabLoadOptions = {
  readonly force?: boolean;
  readonly fingerprint: string;
  readonly active: boolean;
  /** When true, a previous error blocks another fetch until Retry. */
  readonly holdError?: boolean;
};

/**
 * Shared fetch-once helper for task-detail tabs.
 */
export async function loadTabIfNeeded<T>(
  signals: TabLoadSignals<T>,
  options: TabLoadOptions,
  fetch: () => Promise<T>,
): Promise<void> {
  if (!options.active) {
    return;
  }
  if (
    !options.force &&
    signals.loadedFingerprint() === options.fingerprint &&
    signals.data() != null
  ) {
    return;
  }
  if (!options.force && options.holdError === true && signals.error() != null) {
    return;
  }
  if (signals.loading()) {
    return;
  }
  await afterReactiveRun();
  if (untracked(signals.loading)) {
    return;
  }
  signals.loading.set(true);
  signals.error.set(null);
  try {
    signals.data.set(await fetch());
    signals.loadedFingerprint.set(options.fingerprint);
  } catch (err) {
    signals.error.set(errorMessage(err));
    signals.data.set(null);
    signals.loadedFingerprint.set(null);
  } finally {
    signals.loading.set(false);
  }
}

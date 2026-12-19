import { signal } from "nsh";
import {
  DaemonError,
  createBackup,
  errorMessage,
  listBackups,
  restoreBackup,
  setBackupKeepDaily,
  type DaemonClient,
} from "../../../api";
import type { BackupInfo, BackupList } from "../../../generated";
import { formatBackupWhen } from "./format";
import { keepDailyError, parseKeepDaily } from "./keep-daily";

const NEW_HIGHLIGHT_MS = 4_000;

export type DataSettingsController = ReturnType<
  typeof createDataSettingsController
>;

export type DataSettingsControllerOptions = {
  readonly getClient: () => DaemonClient | null;
  /** Re-runs ensure-daemon + connect after a restore stages a restart. */
  readonly reconnectDaemon: () => void | Promise<void>;
  readonly nowMs?: () => number;
};

/**
 * Owns Settings › Data list, backup, keep-daily, and restore flow state.
 */
export function createDataSettingsController(
  options: DataSettingsControllerOptions,
) {
  const list = signal<BackupList | null>(null);
  const loading = signal(true);
  const loadError = signal<string | null>(null);
  const backingUp = signal(false);
  const backupError = signal<string | null>(null);
  const keepDraft = signal("7");
  const keepFieldError = signal<string | null>(null);
  const keepSaving = signal(false);
  const confirmName = signal<string | null>(null);
  const blocked = signal<{ name: string; message: string } | null>(null);
  const restarting = signal(false);
  const restoringLabel = signal<string | null>(null);
  const reconnected = signal<string | null>(null);
  const highlightedName = signal<string | null>(null);
  let highlightTimer: ReturnType<typeof setTimeout> | null = null;

  function now(): number {
    return options.nowMs?.() ?? Date.now();
  }

  function clearHighlightTimer(): void {
    if (highlightTimer != null) {
      clearTimeout(highlightTimer);
      highlightTimer = null;
    }
  }

  function highlight(name: string): void {
    clearHighlightTimer();
    highlightedName.set(name);
    highlightTimer = setTimeout(() => {
      highlightedName.set(null);
      highlightTimer = null;
    }, NEW_HIGHLIGHT_MS);
  }

  function applyList(next: BackupList): void {
    list.set(next);
    keepDraft.set(String(next.keep_daily));
    keepFieldError.set(null);
    loadError.set(null);
  }

  async function reload(): Promise<void> {
    const client = options.getClient();
    if (client == null) {
      loading.set(false);
      loadError.set("Daemon unreachable");
      return;
    }
    loading.set(true);
    loadError.set(null);
    try {
      const next = await listBackups(client);
      applyList(next);
    } catch (caught) {
      loadError.set(errorMessage(caught));
    } finally {
      loading.set(false);
    }
  }

  async function backUpNow(): Promise<void> {
    const client = options.getClient();
    if (client == null || backingUp()) {
      return;
    }
    backingUp.set(true);
    backupError.set(null);
    try {
      const created = await createBackup(client);
      const previous = list();
      if (previous != null) {
        applyList({
          ...previous,
          items: [
            created,
            ...previous.items.filter((item) => item.name !== created.name),
          ],
        });
      } else {
        await reload();
      }
      highlight(created.name);
    } catch (caught) {
      backupError.set(errorMessage(caught));
    } finally {
      backingUp.set(false);
    }
  }

  function setKeepDraft(raw: string): void {
    keepDraft.set(raw);
    keepFieldError.set(keepDailyError(raw));
  }

  async function commitKeepDaily(): Promise<void> {
    const client = options.getClient();
    const parsed = parseKeepDaily(keepDraft());
    if (client == null || parsed == null) {
      keepFieldError.set(keepDailyError(keepDraft()));
      return;
    }
    const current = list()?.keep_daily;
    if (current === parsed) {
      keepFieldError.set(null);
      return;
    }
    keepSaving.set(true);
    keepFieldError.set(null);
    try {
      const kept = await setBackupKeepDaily(client, parsed);
      const previous = list();
      if (previous != null) {
        applyList({ ...previous, keep_daily: kept });
      }
      keepDraft.set(String(kept));
    } catch (caught) {
      keepFieldError.set(errorMessage(caught));
    } finally {
      keepSaving.set(false);
    }
  }

  function askRestore(name: string): void {
    blocked.set(null);
    confirmName.set(name);
  }

  function cancelRestore(): void {
    confirmName.set(null);
    blocked.set(null);
  }

  async function confirmRestore(): Promise<void> {
    const name = confirmName() ?? blocked()?.name;
    const client = options.getClient();
    if (name == null || client == null || restarting()) {
      return;
    }
    const item = list()?.items.find((entry) => entry.name === name);
    const label =
      item != null ? formatBackupWhen(item.created_at, now()) : name;
    try {
      const outcome = await restoreBackup(client, name);
      confirmName.set(null);
      blocked.set(null);
      if (outcome.restart_required) {
        restoringLabel.set(label);
        restarting.set(true);
        await options.reconnectDaemon();
        restarting.set(false);
        reconnected.set(
          `Backup from ${label} restored. Your data from before the restore is the new “Before restore” backup.`,
        );
        await reload();
      }
    } catch (caught) {
      const message = errorMessage(caught);
      const isRefusal =
        caught instanceof DaemonError &&
        (caught.code === "bad_request" || caught.kind === "rejected");
      if (isRefusal) {
        confirmName.set(null);
        blocked.set({ name, message });
        return;
      }
      backupError.set(message);
      confirmName.set(null);
    }
  }

  function dismissReconnected(): void {
    reconnected.set(null);
  }

  function dispose(): void {
    clearHighlightTimer();
  }

  /** Test / screenshot seed for a known listing. */
  function seed(next: BackupList): void {
    applyList(next);
    loading.set(false);
    loadError.set(null);
  }

  /** Test / screenshot seed for UI phases. */
  function seedPhase(input: {
    readonly confirmName?: string | null;
    readonly blocked?: { name: string; message: string } | null;
    readonly restarting?: boolean;
    readonly restoringLabel?: string | null;
    readonly reconnected?: string | null;
    readonly backupError?: string | null;
    readonly backingUp?: boolean;
    readonly highlightedName?: string | null;
    readonly loadError?: string | null;
  }): void {
    if (input.confirmName !== undefined) {
      confirmName.set(input.confirmName);
    }
    if (input.blocked !== undefined) {
      blocked.set(input.blocked);
    }
    if (input.restarting !== undefined) {
      restarting.set(input.restarting);
    }
    if (input.restoringLabel !== undefined) {
      restoringLabel.set(input.restoringLabel);
    }
    if (input.reconnected !== undefined) {
      reconnected.set(input.reconnected);
    }
    if (input.backupError !== undefined) {
      backupError.set(input.backupError);
    }
    if (input.backingUp !== undefined) {
      backingUp.set(input.backingUp);
    }
    if (input.highlightedName !== undefined) {
      highlightedName.set(input.highlightedName);
    }
    if (input.loadError !== undefined) {
      loadError.set(input.loadError);
      loading.set(false);
    }
  }

  function findBackup(name: string): BackupInfo | null {
    return list()?.items.find((item) => item.name === name) ?? null;
  }

  return {
    list,
    loading,
    loadError,
    backingUp,
    backupError,
    keepDraft,
    keepFieldError,
    keepSaving,
    confirmName,
    blocked,
    restarting,
    restoringLabel,
    reconnected,
    highlightedName,
    reload,
    backUpNow,
    setKeepDraft,
    commitKeepDaily,
    askRestore,
    cancelRestore,
    confirmRestore,
    dismissReconnected,
    dispose,
    seed,
    seedPhase,
    findBackup,
    nowMs: now,
  };
}

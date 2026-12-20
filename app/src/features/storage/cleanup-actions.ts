import {
  cleanupStorage,
  dismissStorageRequest,
  errorMessage,
  rescanStorage,
  type DaemonClient,
} from "../../api";
import type {
  CleanupRequest,
  Project,
  StorageItem,
  StorageReport,
} from "../../generated";
import {
  cleanupToastText,
  needsTypedConfirm,
  storageItemName,
} from "./format";
import { waitUntilOpen } from "./wait-open";

export type StorageConfirm =
  | { readonly kind: "ask"; readonly itemId: string }
  | { readonly kind: "typed"; readonly itemId: string };

type Writable<T> = {
  (): T;
  set: (value: T) => void;
};

export type CleanupSignals = {
  readonly report: Writable<StorageReport | null>;
  readonly busy: Writable<boolean>;
  readonly loadError: Writable<string | null>;
  readonly toast: Writable<string | null>;
  readonly confirm: Writable<StorageConfirm | null>;
  readonly typedText: Writable<string>;
};

/**
 * Cleanup, rescan and dismiss actions for the Storage tab.
 */
export function createCleanupActions(options: {
  readonly signals: CleanupSignals;
  readonly getClient: () => DaemonClient | null;
  readonly getProject: () => Project;
  readonly isAlive: () => boolean;
  readonly reload: () => Promise<void>;
  readonly seedExpanded: (next: StorageReport) => void;
}) {
  const s = options.signals;

  async function runCleanup(
    request: CleanupRequest,
    confirmed: boolean,
  ): Promise<void> {
    const client = options.getClient();
    if (client == null) {
      return;
    }
    s.busy.set(true);
    try {
      const outcome = await cleanupStorage(
        client,
        options.getProject().id,
        request,
        confirmed,
      );
      if (!options.isAlive()) {
        return;
      }
      s.toast.set(cleanupToastText(outcome));
      s.confirm.set(null);
      s.typedText.set("");
      await options.reload();
    } catch (caught) {
      if (options.isAlive()) {
        s.loadError.set(errorMessage(caught));
      }
    } finally {
      if (options.isAlive()) {
        s.busy.set(false);
      }
    }
  }

  function requestRemove(item: StorageItem, fromAsk: boolean): void {
    if (fromAsk) {
      s.confirm.set({ kind: "ask", itemId: item.id });
      return;
    }
    if (needsTypedConfirm(item)) {
      s.confirm.set({ kind: "typed", itemId: item.id });
      s.typedText.set("");
      return;
    }
    if (item.class.type === "keep") {
      s.confirm.set({ kind: "ask", itemId: item.id });
      return;
    }
    void runCleanup({ item: item.id }, false);
  }

  function confirmTyped(item: StorageItem): void {
    if (s.typedText().trim() !== storageItemName(item.rel_path)) {
      return;
    }
    void runCleanup({ item: item.id }, true);
  }

  async function rescan(): Promise<void> {
    const client = options.getClient();
    if (client == null) {
      return;
    }
    s.busy.set(true);
    try {
      await waitUntilOpen(client, options.isAlive);
      const next = await rescanStorage(client, options.getProject().id);
      if (options.isAlive()) {
        s.report.set(next);
        options.seedExpanded(next);
      }
    } catch (caught) {
      if (options.isAlive()) {
        s.loadError.set(errorMessage(caught));
      }
    } finally {
      if (options.isAlive()) {
        s.busy.set(false);
      }
    }
  }

  async function dismissAsk(itemId: string): Promise<void> {
    const client = options.getClient();
    if (client == null) {
      return;
    }
    try {
      const next = await dismissStorageRequest(
        client,
        options.getProject().id,
        itemId,
      );
      if (options.isAlive()) {
        s.report.set(next);
      }
    } catch (caught) {
      if (options.isAlive()) {
        s.loadError.set(errorMessage(caught));
      }
    }
  }

  return { runCleanup, requestRemove, confirmTyped, rescan, dismissAsk };
}

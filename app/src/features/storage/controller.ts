import { cleanup, signal } from "nsh";
import {
  errorMessage,
  getStorage,
  listAgents,
  onStorageChanged,
  type DaemonClient,
} from "../../api";
import type {
  Agent,
  Project,
  StorageItem,
  StorageItemKind,
  StorageReport,
} from "../../generated";
import {
  createCleanupActions,
  type StorageConfirm,
} from "./cleanup-actions";
import { createBuildBudgetActions } from "./build-budget";
import { shortStorageId } from "./format";
import { createLocationActions } from "./location-actions";
import { waitUntilOpen } from "./wait-open";

export type StorageFilter = "all" | StorageItemKind;

export type { StorageConfirm };

export type StorageController = ReturnType<typeof createStorageController>;

export type StorageControllerOptions = {
  readonly getClient: () => DaemonClient | null;
  readonly getProject: () => Project;
  readonly nowMs?: () => number;
  readonly pickFolder?: (title?: string) => Promise<string | null>;
};

/**
 * Loads, filters and cleans a project's storage zone.
 */
export function createStorageController(options: StorageControllerOptions) {
  const report = signal<StorageReport | null>(null);
  const agents = signal<readonly Agent[]>([]);
  const loadError = signal<string | null>(null);
  const loading = signal(false);
  const busy = signal(false);
  const filter = signal<StorageFilter>("all");
  const expanded = signal<ReadonlySet<string>>(new Set());
  const confirm = signal<StorageConfirm | null>(null);
  const typedText = signal("");
  const toast = signal<string | null>(null);
  const locationOpen = signal(false);
  const locationDraft = signal("");
  const locationError = signal<string | null>(null);
  const locationTried = signal(false);
  const budgetDraft = signal<string | null>(null);
  const budgetError = signal<string | null>(null);
  let unsub: (() => void) | null = null;
  let alive = true;

  cleanup(() => {
    alive = false;
    unsub?.();
  });

  function nowMs(): number {
    return options.nowMs?.() ?? Date.now();
  }

  async function reload(): Promise<void> {
    const client = options.getClient();
    if (client == null) {
      loadError.set("Daemon unreachable");
      return;
    }
    loading.set(true);
    loadError.set(null);
    try {
      await waitUntilOpen(client, () => alive);
      if (!alive) {
        return;
      }
      const project = options.getProject();
      const [next, list] = await Promise.all([
        getStorage(client, project.id),
        listAgents(client, project.id, true),
      ]);
      if (!alive) {
        return;
      }
      report.set(next);
      agents.set(list);
      seedExpanded(next);
    } catch (caught) {
      if (alive) {
        loadError.set(errorMessage(caught));
      }
    } finally {
      if (alive) {
        loading.set(false);
      }
    }
  }

  function bindEvents(): void {
    const client = options.getClient();
    unsub?.();
    if (client == null) {
      return;
    }
    unsub = onStorageChanged(client, (projectId) => {
      if (projectId === options.getProject().id) {
        void reload();
      }
    });
  }

  function seedExpanded(next: StorageReport): void {
    if (expanded().size > 0) {
      return;
    }
    const first = next.items.find((item) => item.children.length > 0);
    if (first != null) {
      expanded.set(new Set([first.id]));
    }
  }

  function agentName(id: string | undefined): string {
    if (id == null || id === "") {
      return "—";
    }
    const found = agents().find((agent) => agent.id === id);
    return found?.name ?? shortStorageId(id);
  }

  function toggleExpanded(id: string): void {
    const next = new Set(expanded());
    if (next.has(id)) {
      next.delete(id);
    } else {
      next.add(id);
    }
    expanded.set(next);
  }

  const cleanupActions = createCleanupActions({
    signals: { report, busy, loadError, toast, confirm, typedText },
    getClient: options.getClient,
    getProject: options.getProject,
    isAlive: () => alive,
    reload,
    seedExpanded,
  });

  const location = createLocationActions({
    signals: {
      open: locationOpen,
      draft: locationDraft,
      error: locationError,
      tried: locationTried,
      busy,
      toast,
      root: () => report()?.root ?? "",
    },
    getClient: options.getClient,
    getProject: options.getProject,
    pickFolder: options.pickFolder,
    isAlive: () => alive,
    reload,
  });

  const budget = createBuildBudgetActions({
    signals: { draft: budgetDraft, error: budgetError, busy },
    getClient: options.getClient,
    isAlive: () => alive,
    reload,
  });

  function asks(): StorageItem[] {
    const items = flattenItems(report()?.items ?? []);
    return items.filter(
      (item) =>
        item.approval_requested_by != null,
    );
  }

  return {
    report,
    agents,
    loadError,
    loading,
    busy,
    filter,
    expanded,
    confirm,
    typedText,
    toast,
    locationOpen,
    locationDraft,
    locationError,
    locationTried,
    budgetDraft,
    budgetError,
    setBudgetDraft: budget.setDraft,
    saveBudget: budget.save,
    useDefaultBudget: budget.useDefault,
    nowMs,
    reload,
    bindEvents,
    agentName,
    toggleExpanded,
    runCleanup: cleanupActions.runCleanup,
    requestRemove: cleanupActions.requestRemove,
    confirmTyped: cleanupActions.confirmTyped,
    dismissAsk: (itemId: string) => {
      void cleanupActions.dismissAsk(itemId);
    },
    rescan: cleanupActions.rescan,
    openLocation: location.openLocation,
    chooseFolder: location.chooseFolder,
    saveLocation: location.saveLocation,
    asks,
    setFilter: filter.set,
    setTypedText: typedText.set,
    setLocationDraft: locationDraft.set,
    cancelConfirm: () => {
      confirm.set(null);
      typedText.set("");
    },
    hideToast: () => toast.set(null),
    closeLocation: () => locationOpen.set(false),
    seed(next: StorageReport, list: readonly Agent[] = []): void {
      report.set(next);
      agents.set(list);
      seedExpanded(next);
    },
  };
}

function flattenItems(items: readonly StorageItem[]): StorageItem[] {
  const out: StorageItem[] = [];
  for (const item of items) {
    out.push(item);
    out.push(...item.children);
  }
  return out;
}

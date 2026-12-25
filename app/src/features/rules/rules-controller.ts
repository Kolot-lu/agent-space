import { cleanup, signal } from "nsh";
import {
  errorMessage,
  getRule,
  onRulesChanged,
  type DaemonClient,
  type RuleInspect,
} from "../../api";
import type {
  Agent,
  MemoryRecordId,
  ProjectId,
  RuleBatch,
  RulePairIssue,
  RuleView,
  StaleRule,
} from "../../generated";
import { waitUntilOpen } from "../storage/wait-open";
import { createRulesActions, type ReasonKind } from "./rules-actions";
import { rulesSession } from "./rules-host";
import { takeRequestedRulesTab } from "./rules-route";
import type { PlanNodeName, ScopeKind } from "./rules-copy";
import {
  createRulesTransfer,
  type ClipboardWrite,
} from "./rules-import";
import { loadRulesSnapshot, type RulesSnapshot } from "./rules-load";
import { createRulesChecks } from "./rules-checks";
import { createRulesSheet } from "./rules-sheet";

export type RulesTab = "active" | "proposed" | "conflicts" | "stale";

export type { ReasonKind };

export type RulesController = ReturnType<typeof createRulesController>;

export type RulesControllerOptions = {
  readonly getClient: () => DaemonClient | null;
  readonly getProjectId: () => ProjectId | null;
  readonly nowMs?: () => number;
  readonly writeClipboard?: ClipboardWrite;
};

/** Lists, filters, inspector, sheet and hygiene actions for the Rules screen. */
export function createRulesController(options: RulesControllerOptions) {
  const tab = signal<RulesTab>(takeRequestedRulesTab() ?? "active");
  const active = signal<readonly RuleView[]>([]);
  const proposed = signal<readonly RuleView[]>([]);
  const retired = signal<readonly RuleView[]>([]);
  const conflicts = signal<readonly RulePairIssue[]>([]);
  const stale = signal<readonly StaleRule[]>([]);
  const batch = signal<RuleBatch | null>(null);
  const agents = signal<readonly Agent[]>([]);
  const nodes = signal<readonly PlanNodeName[]>([]);
  const roles = signal<readonly string[]>([]);
  const scopeKind = signal<ScopeKind>("all");
  const tag = signal("");
  const selectedId = signal<MemoryRecordId | null>(null);
  const inspect = signal<RuleInspect | null>(null);
  const inspectError = signal<string | null>(null);
  const loading = signal(true);
  const loadError = signal<string | null>(null);
  let alive = true;
  let unsub: (() => void) | null = null;

  const sheet = createRulesSheet({
    getClient: () => options.getClient(),
    getProjectId: () => options.getProjectId(),
    alive: () => alive,
    refresh: () => refresh(),
  });

  const checks = createRulesChecks({
    getClient: () => options.getClient(),
    getProjectId: () => options.getProjectId(),
    alive: () => alive,
    refresh: () => refresh(),
  });

  const transfer = createRulesTransfer({
    getClient: () => options.getClient(),
    getProjectId: () => options.getProjectId(),
    alive: () => alive,
    writeClipboard: options.writeClipboard,
  });

  cleanup(() => {
    dispose();
  });

  function nowMs(): number {
    return options.nowMs?.() ?? Date.now();
  }

  function visibleActive(): readonly RuleView[] {
    const kind = scopeKind();
    const wanted = tag();
    return active().filter((rule) => {
      if (kind !== "all" && rule.scope.type !== kind) {
        return false;
      }
      if (wanted !== "" && !rule.tags.includes(wanted)) {
        return false;
      }
      return true;
    });
  }

  function counts(): {
    readonly active: number;
    readonly proposed: number;
    readonly conflicts: number;
    readonly stale: number;
  } {
    return {
      active: active().length,
      proposed: proposed().length,
      conflicts: conflicts().length,
      stale: stale().length,
    };
  }

  function catalogEmpty(): boolean {
    const total = counts();
    return (
      !loading() &&
      total.active === 0 &&
      total.proposed === 0 &&
      total.conflicts === 0 &&
      total.stale === 0
    );
  }

  function onProjectRules(project: ProjectId): void {
    if (project === options.getProjectId()) {
      void refresh();
    }
  }

  function bind(client: DaemonClient): void {
    if (unsub != null) {
      return;
    }
    unsub = onRulesChanged(client, onProjectRules);
  }

  function markUnreachable(): void {
    loadError.set("Daemon unreachable");
    loading.set(false);
  }

  function session(): { client: DaemonClient; projectId: ProjectId } | null {
    return rulesSession({
      getClient: () => options.getClient(),
      getProjectId: () => options.getProjectId(),
    });
  }

  async function reload(): Promise<void> {
    const client = options.getClient();
    if (client == null) {
      markUnreachable();
      return;
    }
    try {
      await waitUntilOpen(client, () => alive);
    } catch (caught) {
      if (alive) {
        loadError.set(errorMessage(caught));
        loading.set(false);
      }
      return;
    }
    if (!alive) {
      return;
    }
    bind(client);
    await refresh();
  }

  function applySnapshot(snap: RulesSnapshot): void {
    active.set(snap.active);
    proposed.set(snap.proposed);
    retired.set(snap.retired);
    conflicts.set(snap.conflicts);
    stale.set(snap.stale);
    agents.set(snap.agents);
    nodes.set(snap.nodes);
    roles.set(snap.roles);
    batch.set(snap.batch);
  }

  async function refresh(): Promise<void> {
    const ready = session();
    if (ready == null) {
      return;
    }
    loading.set(active().length === 0 && proposed().length === 0);
    loadError.set(null);
    try {
      const snap = await loadRulesSnapshot(ready.client, ready.projectId);
      if (!alive) {
        return;
      }
      applySnapshot(snap);
      const current = selectedId();
      if (current != null) {
        await loadInspect(current);
      }
    } catch (caught) {
      if (alive) {
        loadError.set(errorMessage(caught));
      }
    }
    if (alive) {
      loading.set(false);
    }
  }

  async function loadInspect(id: MemoryRecordId): Promise<void> {
    const ready = session();
    if (ready == null) {
      return;
    }
    inspectError.set(null);
    try {
      inspect.set(await getRule(ready.client, ready.projectId, id));
    } catch (caught) {
      if (alive) {
        inspect.set(null);
        inspectError.set(errorMessage(caught));
      }
    }
  }

  function select(id: MemoryRecordId | null): void {
    selectedId.set(id);
    if (id == null) {
      inspect.set(null);
      inspectError.set(null);
      return;
    }
    void loadInspect(id);
  }

  const actions = createRulesActions({
    alive: () => alive,
    refresh: () => refresh(),
    getClient: () => options.getClient(),
    getProjectId: () => options.getProjectId(),
    selectedId,
    select,
  });

  function openIssue(id: MemoryRecordId): void {
    sheet.closeSheet();
    tab.set("active");
    select(id);
  }

  function dispose(): void {
    alive = false;
    unsub?.();
    unsub = null;
    sheet.stopTimer();
  }

  return {
    tab,
    setTab: (next: RulesTab) => tab.set(next),
    active,
    proposed,
    retired,
    conflicts,
    stale,
    agents,
    nodes,
    roles,
    batch,
    scopeKind,
    setScopeKind: (next: ScopeKind) => scopeKind.set(next),
    tag,
    setTag: (next: string) => tag.set(tag() === next ? "" : next),
    selectedId,
    inspect,
    inspectError,
    loading,
    loadError,
    busy: () =>
      actions.acting() ||
      sheet.sheetBusy() ||
      transfer.transferBusy() ||
      checks.checksBusy(),
    visibleActive,
    counts,
    catalogEmpty,
    nowMs,
    reload,
    select,
    openIssue,
    dispose,
    ...actions,
    ...sheet,
    ...checks,
    ...transfer,
  };
}

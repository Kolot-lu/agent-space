import { signal } from "nsh";
import { errorMessage, killCommand, type DaemonClient } from "../../api";
import type {
  Agent,
  CommandId,
  CommandLimits,
  CommandRun,
  Project,
  SystemLoad,
} from "../../generated";
import {
  countKillableHeavy,
  listKillableRuns,
  newestHeavyId,
} from "./killable";
import {
  SNOOZE_MS,
  deriveGuardView,
  isSnoozeActive,
  nextBannerDismissed,
  shouldAutoOpenAsk,
  shouldShowBanner,
  type GuardView,
} from "./state";

export type MemoryGuardControllerDeps = {
  readonly getClient: () => DaemonClient | null;
  readonly getProjects: () => readonly Project[] | null | undefined;
  readonly getAgents: () => readonly Agent[] | null | undefined;
  readonly onOpenResources: () => void;
  readonly now?: () => number;
};

/**
 * Shell-level memory-guard banner + Ask dialog state.
 */
export function createMemoryGuardController(deps: MemoryGuardControllerDeps) {
  const view = signal<GuardView>(
    deriveGuardView(null, null, null),
  );
  const bannerDismissed = signal(false);
  const dialogOpen = signal(false);
  const askArmed = signal(true);
  const snoozeUntil = signal<number | null>(null);
  const selected = signal<ReadonlySet<string>>(new Set());
  const killable = signal<CommandRun[]>([]);
  const busy = signal(false);
  const error = signal<string | null>(null);
  const killFailures = signal<string[]>([]);
  const now = deps.now ?? (() => Date.now());

  function sync(input: {
    readonly load: SystemLoad | null;
    readonly limits: CommandLimits | null;
    readonly runs: CommandRun[] | null;
  }): void {
    const nextView = deriveGuardView(input.load, input.limits, input.runs);
    const dismissed = nextBannerDismissed({
      ram: nextView.ram,
      warnAt: nextView.warnAt,
      dismissed: bannerDismissed(),
    });
    bannerDismissed.set(dismissed);
    if (nextView.ram < nextView.actAt) {
      askArmed.set(true);
      snoozeUntil.set(null);
    }
    view.set(nextView);
    const rows = listKillableRuns(input.runs ?? []);
    killable.set(rows);
    const snoozed = isSnoozeActive({
      snoozeUntil: snoozeUntil(),
      ram: nextView.ram,
      actAt: nextView.actAt,
      now: now(),
    });
    // Deadline expired (or ram already cleared snooze above): re-arm Ask.
    if (snoozeUntil() != null && !snoozed) {
      snoozeUntil.set(null);
      askArmed.set(true);
    }
    if (
      shouldAutoOpenAsk({
        level: nextView.level,
        policy: nextView.policy,
        killableHeavyCount: countKillableHeavy(input.runs ?? []),
        snoozed,
        askArmed: askArmed(),
      })
    ) {
      openAsk(rows);
    }
  }

  function showBanner(): boolean {
    return shouldShowBanner({
      level: view().level,
      dismissed: bannerDismissed(),
    });
  }

  function dismissBanner(): void {
    bannerDismissed.set(true);
  }

  function openAsk(rows?: CommandRun[]): void {
    const list = rows ?? killable();
    killable.set(list);
    const preselect = newestHeavyId(list);
    selected.set(preselect != null ? new Set([preselect]) : new Set());
    error.set(null);
    killFailures.set([]);
    busy.set(false);
    askArmed.set(false);
    dialogOpen.set(true);
  }

  function openAskFromBanner(): void {
    openAsk();
  }

  function snooze(): void {
    if (busy()) {
      return;
    }
    // Suppress via deadline only — leave askArmed so expiry can reopen at act.
    snoozeUntil.set(now() + SNOOZE_MS);
    dialogOpen.set(false);
    error.set(null);
    killFailures.set([]);
  }

  function closeDialog(): void {
    if (busy()) {
      return;
    }
    dialogOpen.set(false);
  }

  function toggleSelected(id: CommandId): void {
    const next = new Set(selected());
    if (next.has(id)) {
      next.delete(id);
    } else {
      next.add(id);
    }
    selected.set(next);
  }

  function selectedCount(): number {
    return selected().size;
  }

  async function killSelected(): Promise<void> {
    const ids = [...selected()];
    if (ids.length === 0) {
      return;
    }
    const client = deps.getClient();
    if (client == null || client.status !== "open") {
      error.set("daemon unreachable");
      return;
    }
    busy.set(true);
    error.set(null);
    const failures: string[] = [];
    try {
      for (const id of ids) {
        try {
          await killCommand(client, id, "memory");
        } catch (err) {
          failures.push(`${id}: ${errorMessage(err)}`);
        }
      }
      killFailures.set(failures);
      if (failures.length === 0) {
        dialogOpen.set(false);
        selected.set(new Set());
      }
    } finally {
      busy.set(false);
    }
  }

  function openResources(): void {
    deps.onOpenResources();
  }

  /** Screenshot / test seed: force a view and open the dialog with rows. */
  function seedAsk(input: {
    readonly view: GuardView;
    readonly rows: CommandRun[];
    readonly selectedIds?: readonly string[];
  }): void {
    view.set(input.view);
    killable.set(input.rows);
    const ids =
      input.selectedIds ??
      (newestHeavyId(input.rows) != null
        ? [newestHeavyId(input.rows)!]
        : []);
    selected.set(new Set(ids));
    dialogOpen.set(true);
    askArmed.set(false);
    bannerDismissed.set(false);
  }

  /** Screenshot / test seed for the warn banner. */
  function seedBanner(next: GuardView): void {
    view.set(next);
    bannerDismissed.set(false);
  }

  return {
    view,
    dialogOpen,
    killable,
    selected,
    busy,
    error,
    killFailures,
    projects: deps.getProjects,
    agents: deps.getAgents,
    sync,
    showBanner,
    dismissBanner,
    openAskFromBanner,
    openAsk,
    snooze,
    closeDialog,
    toggleSelected,
    selectedCount,
    killSelected,
    openResources,
    seedAsk,
    seedBanner,
  };
}

export type MemoryGuardController = ReturnType<
  typeof createMemoryGuardController
>;

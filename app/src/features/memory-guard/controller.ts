import { computed, linkedSignal, signal, untracked } from "nsh";
import {
  beginDaemonCommand,
  errorMessage,
  killCommand,
  type DaemonClient,
} from "../../api";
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
  bannerRearmAt,
  deriveGuardView,
  isSnoozeActive,
  shouldAutoOpenAsk,
  shouldShowBanner,
  type GuardView,
} from "./state";

export type GuardInput = {
  readonly load: SystemLoad | null;
  readonly limits: CommandLimits | null;
  readonly runs: CommandRun[] | null;
};

export type MemoryGuardControllerDeps = {
  readonly getClient: () => DaemonClient | null;
  readonly getProjects: () => readonly Project[] | null | undefined;
  readonly getAgents: () => readonly Agent[] | null | undefined;
  readonly onOpenResources: () => void;
  readonly now?: () => number;
  /** Live load, limits and runs; without it, feed samples through `sync`. */
  readonly getInput?: () => GuardInput;
};

const NO_INPUT: GuardInput = { load: null, limits: null, runs: null };

/**
 * Shell-level memory-guard banner + Ask dialog state.
 *
 * Everything that follows the load samples is derived (`computed` /
 * `linkedSignal`); only the user's own choices are plain signals, written in
 * handlers.
 */
export function createMemoryGuardController(deps: MemoryGuardControllerDeps) {
  const manual = signal<GuardInput>(NO_INPUT);
  const input = computed(() => deps.getInput?.() ?? manual());
  const now = deps.now ?? (() => Date.now());

  const derivedView = computed(() => {
    const { load, limits, runs } = input();
    return deriveGuardView(load, limits, runs);
  });
  // Seeds (screenshots, tests) override until the next sample.
  const view = linkedSignal<GuardView>(() => derivedView());
  const killable = linkedSignal<CommandRun[]>(() =>
    listKillableRuns(input().runs ?? []),
  );

  // Running counts of samples that re-arm the banner / the Ask dialog.
  const lowSamples = computed((prev: number | undefined) => {
    const v = derivedView();
    return (prev ?? 0) + (v.ram <= bannerRearmAt(v.warnAt) ? 1 : 0);
  });
  const belowActSamples = computed((prev: number | undefined) => {
    const v = derivedView();
    return (prev ?? 0) + (v.ram < v.actAt ? 1 : 0);
  });

  const dismissedAt = signal<number | null>(null);
  const snoozeMark = signal<{ until: number; at: number } | null>(null);
  const busy = signal(false);
  const error = signal<string | null>(null);
  const killFailures = signal<string[]>([]);

  const bannerDismissed = computed(
    () => dismissedAt() != null && dismissedAt() === lowSamples(),
  );
  const snoozed = computed(() => {
    const v = derivedView();
    const mark = snoozeMark();
    const samples = belowActSamples();
    // A drop below act clears the snooze: the mark is only valid for the
    // stretch of samples it was set in.
    return (
      mark != null &&
      mark.at === samples &&
      isSnoozeActive({
        snoozeUntil: mark.until,
        ram: v.ram,
        actAt: v.actAt,
        now: now(),
      })
    );
  });
  const wantsAsk = computed(() => {
    const v = derivedView();
    const isSnoozed = snoozed();
    return shouldAutoOpenAsk({
      level: v.level,
      policy: v.policy,
      killableHeavyCount: countKillableHeavy(input().runs ?? []),
      snoozed: isSnoozed,
      askArmed: true,
    });
  });
  // Opens when the guard asks for it; stays as the user left it until that changes.
  const dialogOpen = linkedSignal<boolean>(() => wantsAsk());
  // Preselects the newest heavy command each time the dialog opens.
  const selected = linkedSignal<ReadonlySet<string>>(() => {
    dialogOpen();
    const preselect = newestHeavyId(untracked(killable));
    return preselect != null ? new Set([preselect]) : new Set();
  });

  /** Feeds one sample when the controller has no `getInput` (tests, harness). */
  function sync(next: GuardInput): void {
    manual.set(next);
    // Evaluate the running counts for this sample.
    lowSamples();
    belowActSamples();
    dialogOpen();
  }

  function showBanner(): boolean {
    lowSamples();
    return shouldShowBanner({
      level: view().level,
      dismissed: bannerDismissed(),
    });
  }

  function dismissBanner(): void {
    dismissedAt.set(lowSamples());
  }

  function openAsk(rows?: CommandRun[]): void {
    if (rows != null) {
      killable.set(rows);
    }
    error.set(null);
    killFailures.set([]);
    busy.set(false);
    dialogOpen.set(true);
  }

  function openAskFromBanner(): void {
    openAsk();
  }

  function snooze(): void {
    if (busy()) {
      return;
    }
    // Suppress via deadline; expiry (or a drop below act) lets Ask reopen.
    snoozeMark.set({ until: now() + SNOOZE_MS, at: belowActSamples() });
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
    const client = beginDaemonCommand(deps.getClient(), busy, error);
    if (client == null) {
      return;
    }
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
    dialogOpen.set(true);
    selected.set(new Set(ids));
    dismissedAt.set(null);
  }

  /** Screenshot / test seed for the warn banner. */
  function seedBanner(next: GuardView): void {
    view.set(next);
    dismissedAt.set(null);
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

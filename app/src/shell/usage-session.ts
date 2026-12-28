import { signal } from "nsh";
import {
  errorMessage,
  getUsageSummary,
  listBudgets,
  type DaemonClient,
} from "../api";
import type {
  BudgetStatusDto,
  Event,
  ProjectId,
  UsageGroupDto,
  UsageSummaryDto,
  UsageWindowDto,
} from "../generated";
import { createDaemonBinding } from "./daemon-binding";

export type UsageSessionQuery = {
  readonly project?: ProjectId;
  readonly window: UsageWindowDto;
  readonly group: UsageGroupDto;
};

/**
 * Token summary and budgets for Settings › Usage & limits and the top-bar line.
 * Loads on demand and refetches on `usage_changed` / `usage_budget`.
 */
export function createUsageSession() {
  const summary = signal<UsageSummaryDto | null>(null);
  const budgets = signal<BudgetStatusDto[]>([]);
  const error = signal<string | null>(null);
  const query = signal<UsageSessionQuery>({
    window: "last7_days",
    group: "role",
  });
  let generation = 0;
  const binding = createDaemonBinding(onEvent);

  async function refresh(): Promise<void> {
    const client = binding.client();
    if (client == null) {
      return;
    }
    const token = ++generation;
    const next = query();
    try {
      const [nextSummary, nextBudgets] = await Promise.all([
        getUsageSummary(client, next),
        listBudgets(client, next.project),
      ]);
      if (token !== generation) {
        return;
      }
      summary.set(nextSummary);
      budgets.set(nextBudgets);
      error.set(null);
    } catch (err) {
      if (token !== generation) {
        return;
      }
      error.set(errorMessage(err));
    }
  }

  function onEvent(event: Event): void {
    if (event.type === "usage_changed" || event.type === "usage_budget") {
      void refresh();
    }
  }

  function detach(): void {
    binding.detach();
    generation += 1;
  }

  async function load(
    client: DaemonClient,
    next?: UsageSessionQuery,
  ): Promise<void> {
    detach();
    if (next != null) {
      query.set(next);
    }
    await binding.load(client, refresh);
  }

  async function setQuery(next: UsageSessionQuery): Promise<void> {
    query.set(next);
    await refresh();
  }

  /** Test / harness seed without a live daemon. */
  function seed(
    nextSummary: UsageSummaryDto | null,
    nextBudgets: readonly BudgetStatusDto[],
  ): void {
    summary.set(nextSummary);
    budgets.set([...nextBudgets]);
  }

  function clear(): void {
    detach();
    summary.set(null);
    budgets.set([]);
    error.set(null);
  }

  return {
    clear,
    summary,
    budgets,
    error,
    query,
    load,
    refresh,
    setQuery,
    seed,
    dispose: detach,
  };
}

export type UsageSession = ReturnType<typeof createUsageSession>;

import { signal } from "nsh";
import {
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
import { createLatestRefresh } from "./latest-refresh";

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
  const binding = createDaemonBinding(onEvent);
  const latest = createLatestRefresh(binding, error);

  function refresh(): Promise<void> {
    const next = query();
    return latest.run(
      (client) =>
        Promise.all([
          getUsageSummary(client, next),
          listBudgets(client, next.project),
        ]),
      ([nextSummary, nextBudgets]) => {
        summary.set(nextSummary);
        budgets.set(nextBudgets);
      },
    );
  }

  function onEvent(event: Event): void {
    if (event.type === "usage_changed" || event.type === "usage_budget") {
      void refresh();
    }
  }

  function detach(): void {
    binding.detach();
    latest.cancel();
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

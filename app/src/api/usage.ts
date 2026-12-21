import type {
  BudgetId,
  BudgetInputDto,
  BudgetStatusDto,
  ProjectId,
  TokenBudgetDto,
  UsageGroupDto,
  UsageSummaryDto,
  UsageWindowDto,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

export type UsageSummaryQuery = {
  readonly project?: ProjectId;
  readonly window: UsageWindowDto;
  readonly group: UsageGroupDto;
};

/**
 * Token totals, grouped rows and the last seven days (`get_usage_summary`).
 * Omitting `project` asks for every project.
 */
export async function getUsageSummary(
  client: DaemonClient,
  query: UsageSummaryQuery,
): Promise<UsageSummaryDto> {
  const outcome = await client.request({
    type: "get_usage_summary",
    ...(query.project != null ? { project: query.project } : {}),
    window: query.window,
    group: query.group,
  });
  return expectOutput(outcome, "usage_summary", "get_usage_summary").summary;
}

/**
 * Standing budget statuses (`list_budgets`). Omitting `project` lists every budget.
 */
export async function listBudgets(
  client: DaemonClient,
  project?: ProjectId,
): Promise<BudgetStatusDto[]> {
  const outcome = await client.request({
    type: "list_budgets",
    ...(project != null ? { project } : {}),
  });
  return expectOutput(outcome, "budgets", "list_budgets").statuses;
}

/**
 * Creates or replaces a standing token budget (`save_budget`).
 */
export async function saveBudget(
  client: DaemonClient,
  input: BudgetInputDto,
): Promise<TokenBudgetDto> {
  const outcome = await client.request({ type: "save_budget", input });
  return expectOutput(outcome, "budget", "save_budget").budget;
}

/**
 * Deletes a standing token budget (`delete_budget`).
 */
export async function deleteBudget(
  client: DaemonClient,
  id: BudgetId,
): Promise<void> {
  const outcome = await client.request({ type: "delete_budget", id });
  expectOutput(outcome, "done", "delete_budget");
}

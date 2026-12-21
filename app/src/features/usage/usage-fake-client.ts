import type { DaemonClient } from "../../api";
import type {
  BudgetStatusDto,
  Command,
  UsageGroupDto,
  UsageSummaryDto,
  UsageWindowDto,
} from "../../generated";
import { createToolingFake, type FakeReply } from "../tooling/tooling-fake";
import {
  USAGE_ACCOUNT,
  USAGE_BUDGETS,
  USAGE_MODEL_SETTINGS,
  USAGE_PROJECTS,
  USAGE_PROVIDERS,
  USAGE_SUMMARY,
  USAGE_SUMMARY_EMPTY,
  USAGE_TASK,
} from "./usage-fixtures";

export type UsageFakeOptions = {
  readonly empty?: boolean;
  readonly saveError?: string;
};

export type UsageFake = {
  readonly client: DaemonClient;
  readonly ready: () => boolean;
  readonly commandLog: () => string;
};

/** In-memory usage daemon for tests and screenshots. */
export function createUsageFakeClient(options?: UsageFakeOptions): UsageFake {
  const empty = options?.empty === true;
  let budgets: BudgetStatusDto[] = empty ? [] : [...USAGE_BUDGETS];
  return createToolingFake("usage-harness", (command) =>
    answer(command, empty, options, budgets, (next) => {
      budgets = next;
    }),
  );
}

function answer(
  command: Command,
  empty: boolean,
  options: UsageFakeOptions | undefined,
  budgets: readonly BudgetStatusDto[],
  setBudgets: (next: BudgetStatusDto[]) => void,
): FakeReply {
  if (command.type === "get_usage_summary") {
    return { type: "usage_summary", summary: summaryFor(command, empty) };
  }
  if (command.type === "list_budgets") {
    return { type: "budgets", statuses: [...budgets] };
  }
  if (command.type === "save_budget") {
    return saveBudget(command, options, budgets, setBudgets);
  }
  if (command.type === "delete_budget") {
    setBudgets(budgets.filter((row) => row.budget.id !== command.id));
    return { type: "done" };
  }
  if (command.type === "list_account_usage") {
    return { type: "account_usage", usage: empty ? [] : [...USAGE_ACCOUNT] };
  }
  if (command.type === "list_providers") {
    return { type: "providers", providers: [...USAGE_PROVIDERS] };
  }
  if (command.type === "list_projects") {
    return { type: "projects", projects: [...USAGE_PROJECTS] };
  }
  if (command.type === "list_tasks") {
    const tasks =
      empty || command.project !== USAGE_TASK.project_id ? [] : [USAGE_TASK];
    return { type: "tasks", tasks };
  }
  if (command.type === "get_model_settings") {
    return { type: "model_settings", settings: USAGE_MODEL_SETTINGS };
  }
  if (command.type === "list_models") {
    return {
      type: "models",
      provider: command.provider,
      models: [],
      source: "fallback",
    };
  }
  return { fail: `unexpected ${command.type}` };
}

function saveBudget(
  command: Extract<Command, { type: "save_budget" }>,
  options: UsageFakeOptions | undefined,
  budgets: readonly BudgetStatusDto[],
  setBudgets: (next: BudgetStatusDto[]) => void,
): FakeReply {
  if (options?.saveError != null) {
    return { fail: options.saveError };
  }
  const saved = {
    id: command.input.id ?? "00000000-0000-0000-0000-0000000000b9",
    scope: command.input.scope,
    period: command.input.period,
    max_tokens: command.input.max_tokens,
  };
  setBudgets([
    ...budgets.filter((row) => row.budget.id !== saved.id),
    {
      budget: saved,
      used: 0,
      percent: 0,
      level: "ok",
      period_start: 0,
    },
  ]);
  return { type: "budget", budget: saved };
}

function summaryFor(
  command: { window: UsageWindowDto; group: UsageGroupDto },
  empty: boolean,
): UsageSummaryDto {
  if (empty) {
    return USAGE_SUMMARY_EMPTY;
  }
  if (command.group === "role") {
    return {
      ...USAGE_SUMMARY,
      rows: [...USAGE_SUMMARY.rows].reverse(),
    };
  }
  return {
    ...USAGE_SUMMARY,
    rows: USAGE_SUMMARY.rows.map((row) => ({
      ...row,
      key: `${command.group}-${row.key}`,
      label: `${command.group} ${row.label}`,
    })),
  };
}

import type {
  BudgetLevelDto,
  BudgetPeriodDto,
  BudgetScopeDto,
  BudgetStatusDto,
  Project,
  Task,
  UsageGroupDto,
  UsageRowDto,
  UsageWindowDto,
} from "../../generated";
import type { ProgressBarTone } from "../../ui";
import { formatTokenCount } from "../workspace/token-format";

export const USAGE_TITLE = "Usage & limits";
export const USAGE_SUBTITLE =
  "Provider limits as each CLI reports them, plus tokens from Kolot Agent Space's own counters.";
export const USAGE_EMPTY_TABLE = "No token usage recorded yet.";
export const USAGE_PAUSE_NOTE =
  "At 100% its agents pause and you get a notification.";
export const USAGE_EXCEEDED_NOTE =
  "Its agents are paused until you raise the budget or the period resets.";
export const MAX_TOKENS_ERROR = "must be greater than 0";

export const GROUP_OPTIONS: readonly {
  readonly value: UsageGroupDto;
  readonly label: string;
}[] = [
  { value: "project", label: "Project" },
  { value: "role", label: "Role" },
  { value: "agent", label: "Agent" },
  { value: "task", label: "Task" },
  { value: "model", label: "Model" },
];

export const WINDOW_OPTIONS: readonly {
  readonly value: UsageWindowDto;
  readonly label: string;
}[] = [
  { value: "today", label: "Today" },
  { value: "last7_days", label: "Last 7 days" },
  { value: "this_week", label: "This week" },
  { value: "this_month", label: "This month" },
  { value: "all", label: "All" },
];

export const PERIOD_OPTIONS: readonly {
  readonly value: BudgetPeriodDto;
  readonly label: string;
}[] = [
  { value: "day", label: "Day" },
  { value: "week", label: "Week" },
  { value: "month", label: "Month" },
  { value: "total", label: "Total" },
];

export const SCOPE_KIND_OPTIONS: readonly {
  readonly value: BudgetScopeDto["kind"];
  readonly label: string;
}[] = [
  { value: "all_projects", label: "All projects" },
  { value: "project", label: "Project" },
  { value: "role", label: "Role in project" },
  { value: "task", label: "Task" },
];

const WEEKDAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"] as const;

/** Scope label: All projects / project / project · role / task title. */
export function budgetScopeLabel(
  scope: BudgetScopeDto,
  projects: readonly Project[],
  tasks: readonly Task[],
): string {
  if (scope.kind === "all_projects") {
    return "All projects";
  }
  if (scope.kind === "project") {
    return projectName(scope.project, projects);
  }
  if (scope.kind === "role") {
    return `${projectName(scope.project, projects)} · ${scope.role}`;
  }
  const task = tasks.find((item) => item.id === scope.task);
  return task?.title ?? scope.task;
}

export function budgetPeriodLabel(period: BudgetPeriodDto): string {
  if (period === "day") {
    return "per day";
  }
  if (period === "week") {
    return "per week";
  }
  if (period === "month") {
    return "per month";
  }
  return "total";
}

export function budgetRowTitle(
  status: BudgetStatusDto,
  projects: readonly Project[],
  tasks: readonly Task[],
): string {
  return `${budgetScopeLabel(status.budget.scope, projects, tasks)} · ${budgetPeriodLabel(status.budget.period)}`;
}

export function budgetUsedLabel(status: BudgetStatusDto): string {
  const used = formatTokenCount(status.used);
  const max = formatTokenCount(status.budget.max_tokens);
  return `${used} / ${max} · ${Math.round(status.percent)}%`;
}

/** Meter tone from the server level; the UI does not recompute 80/100. */
export function budgetTone(level: BudgetLevelDto): ProgressBarTone {
  if (level === "warning") {
    return "warn";
  }
  if (level === "exceeded") {
    return "fail";
  }
  return "default";
}

export function budgetValueClass(level: BudgetLevelDto): string {
  if (level === "warning") {
    return "text-[12px] text-s-wait tabular-nums";
  }
  if (level === "exceeded") {
    return "text-[12px] text-s-fail tabular-nums";
  }
  return "text-[12px] text-foreground tabular-nums";
}

export function firstAlertBudget(
  statuses: readonly BudgetStatusDto[],
): BudgetStatusDto | null {
  return (
    statuses.find((status) => status.level === "exceeded") ??
    statuses.find((status) => status.level === "warning") ??
    null
  );
}

export function bannerCopy(
  status: BudgetStatusDto,
  projects: readonly Project[],
  tasks: readonly Task[],
): string {
  const name = budgetScopeLabel(status.budget.scope, projects, tasks);
  const head = `${name} is at ${Math.round(status.percent)}% of its ${budgetPeriodLabel(status.budget.period)} budget.`;
  if (status.level === "exceeded") {
    return `${head} ${USAGE_EXCEEDED_NOTE}`;
  }
  return `${head} ${USAGE_PAUSE_NOTE}`;
}

export function usageRowTokens(row: UsageRowDto): number {
  return (
    row.tokens.input +
    row.tokens.output +
    row.tokens.cache_read +
    row.tokens.cache_write
  );
}

/** Highest tokens first; equal totals keep a stable label order. */
export function sortUsageRows(rows: readonly UsageRowDto[]): UsageRowDto[] {
  return [...rows].sort((left, right) => {
    const byTokens = usageRowTokens(right) - usageRowTokens(left);
    if (byTokens !== 0) {
      return byTokens;
    }
    return left.label.localeCompare(right.label);
  });
}

export function parseMaxTokens(raw: string): number | null {
  const trimmed = raw.trim();
  if (!/^[0-9]+$/.test(trimmed)) {
    return null;
  }
  const value = Number(trimmed);
  if (!Number.isInteger(value) || value <= 0) {
    return null;
  }
  return value;
}

export function usageTableHeading(window: UsageWindowDto): string {
  const match = WINDOW_OPTIONS.find((option) => option.value === window);
  const label = (match?.label ?? "Last 7 days").toLowerCase();
  return `Tokens · ${label}`;
}

export function dayLabel(day: string): string {
  const date = new Date(`${day}T00:00:00`);
  if (Number.isNaN(date.getTime())) {
    return day;
  }
  return WEEKDAYS[date.getDay()] ?? day;
}

function projectName(id: string, projects: readonly Project[]): string {
  return projects.find((project) => project.id === id)?.name ?? id;
}

import type {
  AccountUsageDto,
  BudgetStatusDto,
  ModelSettings,
  Project,
  ProviderInfo,
  Task,
  UsageRowDto,
  UsageSummaryDto,
} from "../../generated";
import { SAMPLE_PROVIDERS } from "../settings/sample-models";
import { SAMPLE_WORKSPACE_PROJECT } from "../workspace/sample-agents";
import {
  SAMPLE_ACCOUNT_USAGE_CLAUDE,
  SAMPLE_ACCOUNT_USAGE_WARN,
} from "../../shell/usage-sample";

export const USAGE_PROJECT_LANDING: Project = {
  ...SAMPLE_WORKSPACE_PROJECT,
  id: "22222222-2222-4222-8222-222222222222",
  name: "landing",
};

export const USAGE_PROJECTS: readonly Project[] = [
  SAMPLE_WORKSPACE_PROJECT,
  USAGE_PROJECT_LANDING,
];

export const USAGE_PROVIDERS: readonly ProviderInfo[] = [
  { ...SAMPLE_PROVIDERS[0]!, display_name: "Claude Code" },
  { ...SAMPLE_PROVIDERS[1]!, display_name: "Cursor" },
];

export const USAGE_ACCOUNT: readonly AccountUsageDto[] = [
  SAMPLE_ACCOUNT_USAGE_CLAUDE,
  {
    ...SAMPLE_ACCOUNT_USAGE_WARN,
    provider: "cursor",
  },
];

export const USAGE_TASK: Task = {
  id: "33333333-3333-4333-8333-333333333333",
  project_id: SAMPLE_WORKSPACE_PROJECT.id,
  title: "Orders API",
  spec: { description: "Ship orders", steps: [], files: [], acceptance: [] },
  role: "backend",
  status: { type: "in_progress" },
  depends_on: [],
  active_ms: 12_000,
  summary: "Orders endpoint in review",
};

export const USAGE_MODEL_SETTINGS: ModelSettings = {
  global: {
    coordinator: { provider: "claude", model: "sonnet" },
    worker: { provider: "claude", model: "sonnet" },
  },
  roles: [
    {
      role: "backend",
      model: { provider: "claude", model: "sonnet" },
    },
  ],
};

const ROLE_ROWS: UsageRowDto[] = [
  row("backend", "backend", 6_100_000, 40),
  row("frontend", "frontend", 3_900_000, 25),
  row("coordinator", "coordinator", 3_400_000, 22),
  row("tests", "tests", 1_900_000, 13),
];

export const USAGE_SUMMARY: UsageSummaryDto = {
  today: 1_100_000,
  this_week: 6_400_000,
  rows: ROLE_ROWS,
  daily: [
    { day: "2026-12-14", total: 1_200_000 },
    { day: "2026-12-15", total: 1_800_000 },
    { day: "2026-12-16", total: 2_400_000 },
    { day: "2026-12-17", total: 1_100_000 },
    { day: "2026-12-18", total: 2_900_000 },
    { day: "2026-12-19", total: 600_000 },
    { day: "2026-12-20", total: 2_800_000 },
  ],
  output_raw_bytes: 12_582_912,
  output_delivered_bytes: 1_048_576,
};

export const USAGE_SUMMARY_EMPTY: UsageSummaryDto = {
  today: 0,
  this_week: 0,
  rows: [],
  daily: [
    { day: "2026-12-14", total: 0 },
    { day: "2026-12-15", total: 0 },
    { day: "2026-12-16", total: 0 },
    { day: "2026-12-17", total: 0 },
    { day: "2026-12-18", total: 0 },
    { day: "2026-12-19", total: 0 },
    { day: "2026-12-20", total: 0 },
  ],
  output_raw_bytes: 0,
  output_delivered_bytes: 0,
};

/** Popover kept-out props from a usage summary; default window is last 7 days. */
export function keptOutFromSummary(
  summary: UsageSummaryDto,
): { raw: number; delivered: number; window: "last7_days" } {
  return {
    raw: summary.output_raw_bytes,
    delivered: summary.output_delivered_bytes,
    window: "last7_days",
  };
}

export const USAGE_BUDGETS: readonly BudgetStatusDto[] = [
  status("b1", { kind: "project", project: SAMPLE_WORKSPACE_PROJECT.id }, "day", 5_000_000, 2_100_000, 42, "ok"),
  status("b2", { kind: "project", project: USAGE_PROJECT_LANDING.id }, "month", 5_000_000, 4_100_000, 82, "warning"),
  status("b3", { kind: "all_projects" }, "week", 5_000_000, 5_200_000, 104, "exceeded"),
];

function row(
  key: string,
  label: string,
  total: number,
  share: number,
): UsageRowDto {
  return {
    key,
    label,
    tokens: { input: total, output: 0, cache_read: 0, cache_write: 0 },
    share_percent: share,
  };
}

function status(
  id: string,
  scope: BudgetStatusDto["budget"]["scope"],
  period: BudgetStatusDto["budget"]["period"],
  max: number,
  used: number,
  percent: number,
  level: BudgetStatusDto["level"],
): BudgetStatusDto {
  return {
    budget: {
      id: `00000000-0000-0000-0000-0000000000${id}`,
      scope,
      period,
      max_tokens: max,
    },
    used,
    percent,
    level,
    period_start: 0,
  };
}

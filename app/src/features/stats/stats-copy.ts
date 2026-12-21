import type {
  ModelHintDto,
  ModelStatsRowDto,
  ProviderInfo,
  StatsWindowDto,
} from "../../generated";
import { formatTokenCount } from "../workspace/token-format";
import { displayNameOf } from "../../ui";
import { formatActiveDuration } from "./stats-format";

/** First-pass below this percent uses warn styling. */
export const FIRST_PASS_WARN_PERCENT = 75;

export const STATS_TITLE = "Model stats";
export const STATS_SUBTITLE =
  "How each provider and model performs per role on this machine's projects. Click a column to sort.";
export const STATS_EMPTY = "No finished tasks in this window yet.";
export const STATS_FOOTNOTE =
  "First-pass accept = approved at the first review. Rework = average send-backs per task. Sizes come from task estimates (S ≤ 1h, M ≤ 3h, L > 3h).";

export const ALL_PROJECTS = "all";

export const STATS_WINDOW_OPTIONS: readonly {
  readonly value: StatsWindowDto;
  readonly label: string;
}[] = [
  { value: "last7_days", label: "7 days" },
  { value: "last30_days", label: "30 days" },
  { value: "all", label: "All" },
];

export type StatsSortKey =
  | "model"
  | "role"
  | "tasks"
  | "firstPass"
  | "rework"
  | "active"
  | "tokens";

export type StatsSort = {
  readonly key: StatsSortKey;
  readonly dir: 1 | -1;
};

export const STATS_COLUMNS: readonly {
  readonly key: StatsSortKey;
  readonly label: string;
  readonly width: string;
}[] = [
  { key: "model", label: "Provider · model", width: "flex-[1.6]" },
  { key: "role", label: "Role", width: "w-[88px]" },
  { key: "tasks", label: "Tasks", width: "w-[56px]" },
  { key: "firstPass", label: "First-pass accept", width: "w-[148px]" },
  { key: "rework", label: "Rework", width: "w-[64px]" },
  { key: "active", label: "Avg active · S / M / L", width: "flex-1" },
  { key: "tokens", label: "Tokens / task", width: "w-[96px]" },
];

/** Stable row id from provider, model and role. */
export function statsRowKey(row: ModelStatsRowDto): string {
  return `${row.provider}:${row.model}:${row.role}`;
}

/** First-pass below the warn threshold. */
export function firstPassWarns(percent: number): boolean {
  return percent < FIRST_PASS_WARN_PERCENT;
}

/** Integer percent for display. */
export function firstPassLabel(percent: number): string {
  return `${Math.round(percent)}%`;
}

/** One decimal send-back average. */
export function reworkLabel(avg: number): string {
  return avg.toFixed(1);
}

/** `31m / 1h 20m / —`, with `≈` when any task used the fallback. */
export function activeCellLabel(row: ModelStatsRowDto): string {
  const parts = [
    formatActiveDuration(row.active_avg.s),
    formatActiveDuration(row.active_avg.m),
    formatActiveDuration(row.active_avg.l),
  ].join(" / ");
  return row.active_estimated ? `≈ ${parts}` : parts;
}

/** Compact tokens per task. */
export function tokensCellLabel(row: ModelStatsRowDto): string {
  return formatTokenCount(row.tokens_per_task);
}

/** Unattributed footnote, or empty when every Done task had ledger rows. */
export function unattributedFootnote(count: number): string {
  if (count <= 0) {
    return "";
  }
  return `${count} finished tasks without token data are not shown.`;
}

/** Hint banner copy from the suggested and current numbers. */
export function hintBannerCopy(
  hint: ModelHintDto,
  providers: readonly ProviderInfo[],
): string {
  const name = displayNameOf(hint.suggested_provider, providers);
  const fewer = fewerTokensPercent(
    hint.suggested_tokens_per_task,
    hint.current_tokens_per_task,
  );
  const suggested = Math.round(hint.suggested_first_pass);
  const current = Math.round(hint.current_first_pass);
  return `${name} (${hint.suggested_model}) uses ${fewer}% fewer tokens per task for ${hint.role} with similar first-pass accept (${suggested}% vs ${current}%).`;
}

/** Next sort: first click descending, second click ascending. */
export function nextStatsSort(
  current: StatsSort | null,
  key: StatsSortKey,
): StatsSort {
  if (current == null || current.key !== key) {
    return { key, dir: -1 };
  }
  return { key, dir: current.dir === -1 ? 1 : -1 };
}

/** Header label with the active sort marker. */
export function sortHeaderLabel(
  label: string,
  key: StatsSortKey,
  sort: StatsSort | null,
): string {
  if (sort == null || sort.key !== key) {
    return label;
  }
  return sort.dir === 1 ? `${label} ↑` : `${label} ↓`;
}

/** Rows in server order until the user sorts a column. */
export function sortStatsRows(
  rows: readonly ModelStatsRowDto[],
  sort: StatsSort | null,
  providers: readonly ProviderInfo[],
): ModelStatsRowDto[] {
  if (sort == null) {
    return [...rows];
  }
  const copy = [...rows];
  copy.sort((left, right) => compareRows(left, right, sort, providers));
  return copy;
}

function fewerTokensPercent(suggested: number, current: number): number {
  if (current <= 0) {
    return 0;
  }
  return Math.round(((current - suggested) / current) * 100);
}

function compareRows(
  left: ModelStatsRowDto,
  right: ModelStatsRowDto,
  sort: StatsSort,
  providers: readonly ProviderInfo[],
): number {
  const primary = compareByKey(left, right, sort.key, providers) * sort.dir;
  if (primary !== 0) {
    return primary;
  }
  return statsRowKey(left).localeCompare(statsRowKey(right));
}

function compareByKey(
  left: ModelStatsRowDto,
  right: ModelStatsRowDto,
  key: StatsSortKey,
  providers: readonly ProviderInfo[],
): number {
  if (key === "model") {
    return modelLabel(left, providers).localeCompare(modelLabel(right, providers));
  }
  if (key === "role") {
    return left.role.localeCompare(right.role);
  }
  if (key === "tasks") {
    return left.tasks - right.tasks;
  }
  if (key === "firstPass") {
    return left.first_pass_percent - right.first_pass_percent;
  }
  if (key === "rework") {
    return left.rework_avg - right.rework_avg;
  }
  if (key === "active") {
    return activeTotal(left) - activeTotal(right);
  }
  return left.tokens_per_task - right.tokens_per_task;
}

function modelLabel(
  row: ModelStatsRowDto,
  providers: readonly ProviderInfo[],
): string {
  return `${displayNameOf(row.provider, providers)} ${row.model}`;
}

function activeTotal(row: ModelStatsRowDto): number {
  return (
    (row.active_avg.s ?? 0) + (row.active_avg.m ?? 0) + (row.active_avg.l ?? 0)
  );
}

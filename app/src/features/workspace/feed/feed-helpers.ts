import type {
  Agent,
  AutonomyMode,
  AutonomyStopReason,
  FeedEntryDto,
  ReportDto,
  ReportOutcome,
  Task,
} from "../../../generated";
import type { StatusKind } from "../../../ui";
import { formatTokenCount } from "../token-format";

/** Default page size for `list_feed` / `list_reports`. */
export const FEED_PAGE_SIZE = 50;

/** How many changed-file paths a report card shows before "+N more". */
export const REPORT_FILE_PREVIEW = 3;

export type OutcomeBadge = {
  readonly kind: StatusKind;
  readonly label: string;
};

export type StreamRow =
  | {
      readonly source: "activity";
      readonly id: string;
      readonly at: number;
    }
  | {
      readonly source: "feed";
      readonly id: string;
      readonly at: number;
      readonly entry: FeedEntryDto;
    };

const MODE_LABEL: Record<AutonomyMode, string> = {
  manual: "Manual",
  semi: "Semi",
  auto: "Auto",
};

const MODE_HINT: Record<AutonomyMode, string> = {
  manual: "approves every task start",
  semi: "asks before merges",
  auto: "runs until a stop condition",
};

/**
 * Inserts or replaces an item keyed by `id`. Later writes win.
 */
export function upsertById<T extends { readonly id: string }>(
  items: readonly T[],
  next: T,
): T[] {
  return [...items.filter((item) => item.id !== next.id), next];
}

/**
 * Merges two lists by id. Items in `live` replace matching ids from `base`.
 */
export function mergeById<T extends { readonly id: string }>(
  base: readonly T[],
  live: readonly T[],
): T[] {
  const byId = new Map<string, T>();
  for (const item of base) {
    byId.set(item.id, item);
  }
  for (const item of live) {
    byId.set(item.id, item);
  }
  return [...byId.values()];
}

/**
 * Chronological feed order (oldest first). Ties break on id.
 */
export function sortFeedByTime(
  entries: readonly FeedEntryDto[],
): FeedEntryDto[] {
  return [...entries].sort((a, b) => a.at - b.at || a.id.localeCompare(b.id));
}

/**
 * Interleaves coordinator activity with feed lines by Unix ms.
 * Activity rows win ties so chat stays above a simultaneous report.
 */
export function interleaveByTime(rows: readonly StreamRow[]): StreamRow[] {
  return [...rows].sort((a, b) => {
    if (a.at !== b.at) {
      return a.at - b.at;
    }
    if (a.source !== b.source) {
      return a.source === "activity" ? -1 : 1;
    }
    return a.id.localeCompare(b.id);
  });
}

/**
 * Oldest loaded feed id, used as `before` for the next page.
 */
export function oldestFeedId(
  entries: readonly FeedEntryDto[],
): FeedEntryDto["id"] | undefined {
  const sorted = sortFeedByTime(entries);
  return sorted[0]?.id;
}

/**
 * Outcome → status pill. Completed maps to the design label "Done".
 */
export function outcomeBadge(outcome: ReportOutcome): OutcomeBadge {
  if (outcome === "completed") {
    return { kind: "done", label: "Done" };
  }
  if (outcome === "blocked") {
    return { kind: "waiting", label: "Blocked" };
  }
  if (outcome === "failed") {
    return { kind: "failed", label: "Failed" };
  }
  return { kind: "failed", label: "Crashed" };
}

/**
 * One-line autonomy stop reason for the banner and system feed lines.
 */
export function stopReasonText(reason: AutonomyStopReason): string {
  if (reason.kind === "budget_tokens") {
    return `used ${formatTokenCount(reason.used)} of ${formatTokenCount(reason.limit)} tokens`;
  }
  if (reason.kind === "budget_time") {
    return `used ${reason.minutes} minutes`;
  }
  if (reason.kind === "repeated_failures") {
    return `task failed ${reason.count} times`;
  }
  if (reason.kind === "unanswerable_permission") {
    return "permission";
  }
  if (reason.kind === "phase_finished") {
    return "phase finished";
  }
  if (reason.kind === "plan_finished") {
    return "plan finished";
  }
  return "paused by you";
}

/**
 * Compact system line for an autonomy feed entry.
 */
export function autonomyLineText(entry: FeedEntryDto): string {
  const text = entry.text.trim();
  if (text !== "") {
    return text;
  }
  return "Autonomy stopped";
}

export function autonomyModeLabel(mode: AutonomyMode): string {
  return MODE_LABEL[mode];
}

export function autonomyModeHint(mode: AutonomyMode): string {
  return MODE_HINT[mode];
}

/**
 * Task title from data already loaded; "task" when missing.
 */
export function taskTitleOf(
  tasks: readonly Task[] | null | undefined,
  taskId: Task["id"] | undefined,
): string {
  if (taskId == null || tasks == null) {
    return "task";
  }
  return tasks.find((task) => task.id === taskId)?.title ?? "task";
}

/**
 * Agent name from the workspace list; empty when unknown.
 */
export function agentNameOf(
  agents: readonly Agent[],
  agentId: Agent["id"] | undefined,
): string {
  if (agentId == null) {
    return "";
  }
  return agents.find((agent) => agent.id === agentId)?.name ?? "";
}

export function lookupReport(
  reports: readonly ReportDto[],
  reportId: ReportDto["id"],
): ReportDto | undefined {
  return reports.find((report) => report.id === reportId);
}

/**
 * First paths of a report plus how many remain.
 */
export function previewChangedFiles(paths: readonly string[]): {
  readonly shown: readonly string[];
  readonly more: number;
} {
  const shown = paths.slice(0, REPORT_FILE_PREVIEW);
  return { shown, more: Math.max(0, paths.length - shown.length) };
}

/**
 * True when the first page is full, so older entries may exist.
 */
export function pageHasMore(count: number, pageSize: number = FEED_PAGE_SIZE): boolean {
  return count >= pageSize;
}

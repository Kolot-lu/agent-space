import type {
  Agent,
  FeedEntryDto,
  ReportDto,
  ReportOutcome,
  Task,
} from "../../../generated";
import type { StatusKind } from "../../../ui";
export {
  autonomyModeHint,
  autonomyModeLabel,
  stopReasonText,
} from "../../autonomy/autonomy-copy";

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
 * Puts agent rows and feed rows in time order; at the same time an agent row comes first.
 * Each list keeps its own order (agent rows by `seq`, feed rows by time), so nothing is sorted.
 */
export function interleaveByTime<A extends StreamRow, F extends StreamRow>(
  activity: readonly A[],
  feed: readonly F[],
): Array<A | F> {
  const rows: Array<A | F> = [];
  let next = 0;
  for (const row of activity) {
    while (next < feed.length && feed[next]!.at < row.at) {
      rows.push(feed[next++]!);
    }
    rows.push(row);
  }
  while (next < feed.length) {
    rows.push(feed[next++]!);
  }
  return rows;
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
 * Compact system line for an autonomy feed entry.
 */
export function autonomyLineText(entry: FeedEntryDto): string {
  const text = entry.text.trim();
  if (text !== "") {
    return text;
  }
  return "Autonomy stopped";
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

import type { Agent, ChangeAuthorDto, ChangesetDto } from "../../generated";
import type { IconName, StatusKind } from "../../ui";
import { formatClockHm } from "../../ui";
import { mapChangeItem } from "./change-item-map";

export type HistoryStatus =
  | "needs_approval"
  | "failed"
  | "undone"
  | "applied"
  | "rejected";

export type HistoryItemLine = {
  readonly label: string;
  readonly secretKeys: readonly string[];
};

export type HistorySummary = {
  readonly id: string;
  readonly shortId: string;
  readonly title: string;
  readonly authorLabel: string;
  readonly authorIcon: IconName;
  readonly itemCount: number;
  readonly itemCountLabel: string;
  readonly when: string;
  readonly status: HistoryStatus;
  readonly statusLabel: string;
  readonly statusKind: StatusKind;
  readonly canUndo: boolean;
  readonly canReview: boolean;
  readonly items: readonly HistoryItemLine[];
};

const MONTHS = [
  "Jan",
  "Feb",
  "Mar",
  "Apr",
  "May",
  "Jun",
  "Jul",
  "Aug",
  "Sep",
  "Oct",
  "Nov",
  "Dec",
] as const;

const STATUS_LABEL: Record<HistoryStatus, string> = {
  needs_approval: "Needs approval",
  failed: "Failed",
  undone: "Undone",
  applied: "Applied",
  rejected: "Rejected",
};

const STATUS_KIND: Record<HistoryStatus, StatusKind> = {
  needs_approval: "waiting",
  failed: "failed",
  undone: "idle",
  applied: "done",
  rejected: "failed",
};

/**
 * Maps a changeset to the Change history row: status, actions and author.
 */
export function mapChangeHistory(
  sheet: ChangesetDto,
  agents: readonly Agent[],
  nowMs: number,
): HistorySummary {
  const status = historyStatus(sheet);
  const author = authorOf(sheet.author, agents);
  return {
    id: sheet.id,
    shortId: shortChangesetId(sheet.id),
    title: sheet.reason,
    authorLabel: author.label,
    authorIcon: author.icon,
    itemCount: sheet.items.length,
    itemCountLabel: itemCountLabel(sheet.items.length),
    when: formatChangeWhen(sheet.created_at, nowMs),
    status,
    statusLabel: STATUS_LABEL[status],
    statusKind: STATUS_KIND[status],
    canUndo: sheet.items.some(
      (item) => item.status === "applied" && item.has_undo,
    ),
    canReview: sheet.items.some((item) => item.status === "pending"),
    items: sheet.items.map((item) => {
      const view = mapChangeItem(item);
      return { label: view.label, secretKeys: view.secretKeys };
    }),
  };
}

export function historyStatus(sheet: ChangesetDto): HistoryStatus {
  if (sheet.items.some((item) => item.status === "pending")) {
    return "needs_approval";
  }
  if (sheet.items.some((item) => item.status === "failed")) {
    return "failed";
  }
  if (
    sheet.items.length > 0 &&
    sheet.items.every((item) => item.status === "rejected")
  ) {
    return "rejected";
  }
  if (isFullyUndone(sheet)) {
    return "undone";
  }
  return "applied";
}

export function newestFirst(
  sheets: readonly ChangesetDto[],
): ChangesetDto[] {
  return [...sheets].sort((left, right) => right.created_at - left.created_at);
}

export function formatChangeWhen(atMs: number, nowMs: number): string {
  const at = new Date(atMs);
  const now = new Date(nowMs);
  if (
    at.getFullYear() === now.getFullYear() &&
    at.getMonth() === now.getMonth() &&
    at.getDate() === now.getDate()
  ) {
    return formatClockHm(atMs);
  }
  return `${MONTHS[at.getMonth()]} ${at.getDate()}`;
}

export function shortChangesetId(id: string): string {
  return id.length <= 8 ? id : id.slice(0, 8);
}

function isFullyUndone(sheet: ChangesetDto): boolean {
  const undone = sheet.items.filter((item) => item.status === "undone");
  if (undone.length === 0) {
    return false;
  }
  return sheet.items.every(
    (item) => item.status === "undone" || item.status === "rejected",
  );
}

function authorOf(
  author: ChangeAuthorDto,
  agents: readonly Agent[],
): { readonly label: string; readonly icon: IconName } {
  if (author.type === "user") {
    return { label: "you", icon: "user" };
  }
  if (author.type === "system") {
    return { label: "system", icon: "cpu" };
  }
  if (author.type === "client") {
    return { label: author.name, icon: "external" };
  }
  const found = agents.find((agent) => agent.id === author.agent);
  if (found?.kind === "coordinator") {
    return { label: "coordinator", icon: "spark" };
  }
  return {
    label: found?.name ?? shortChangesetId(author.agent),
    icon: "spark",
  };
}

function itemCountLabel(count: number): string {
  return count === 1 ? "1 item" : `${count} items`;
}

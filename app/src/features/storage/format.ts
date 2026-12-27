import type {
  CleanupOutcome,
  KeepReason,
  StorageClass,
  StorageItem,
  StorageItemKind,
} from "../../generated";
import { formatByteSize, type IconName } from "../../ui";

const AUTO_MS = 24 * 60 * 60 * 1000;

export const KEEP_REASON_LABEL: Record<KeepReason, string> = {
  agent_attached: "agent attached",
  uncommitted: "uncommitted changes",
  unmerged: "unmerged commits",
  in_use: "in use",
  recent: "recent artifact",
};

export const KEEP_REASON_TIP: Record<KeepReason, string> = {
  agent_attached: "An agent is attached to this worktree.",
  uncommitted: "This worktree has uncommitted changes.",
  unmerged: "This worktree has unmerged commits.",
  in_use: "An agent is running here. Stop it first.",
  recent: "Kept for 7 days so reports keep their output.",
};

const KIND_ICON: Record<StorageItemKind, IconName> = {
  worktree: "branch",
  cache: "layers",
  temp: "clock",
  artifact: "file",
  other: "file",
};

const KIND_LABEL: Record<StorageItemKind, string> = {
  worktree: "Worktree",
  cache: "Cache",
  temp: "Temp",
  artifact: "Artifact",
  other: "Other",
};

/**
 * Formats a storage size with the shared byte formatter.
 */
export function formatStorageSize(bytes: number): string {
  return formatByteSize(bytes);
}

/**
 * True when `path` is absolute on Unix or Windows.
 */
export function isAbsoluteStoragePath(path: string): boolean {
  const trimmed = path.trim();
  if (trimmed.startsWith("/")) {
    return true;
  }
  return /^[A-Za-z]:[\\/]/.test(trimmed);
}

/**
 * Last path segment used as the typed-confirm name.
 */
export function storageItemName(relPath: string): string {
  const parts = relPath.split("/").filter((part) => part !== "");
  return parts[parts.length - 1] ?? relPath;
}

/**
 * Nested cache path relative to its worktree, e.g. `target/`.
 */
export function nestedStoragePath(relPath: string, parentPath: string): string {
  const prefix = parentPath.endsWith("/") ? parentPath : `${parentPath}/`;
  if (!relPath.startsWith(prefix)) {
    return relPath;
  }
  const rest = relPath.slice(prefix.length);
  return rest.endsWith("/") ? rest : `${rest}/`;
}

/**
 * Short owner fallback when the agent name is unknown.
 */
export function shortStorageId(id: string): string {
  return id.length <= 8 ? id : id.slice(0, 8);
}

export function kindIcon(kind: StorageItemKind): IconName {
  return KIND_ICON[kind];
}

export function kindLabel(kind: StorageItemKind): string {
  return KIND_LABEL[kind];
}

/**
 * Class badge copy: Free · Auto-remove in N h · Keep · reason.
 */
export function classBadgeLabel(cls: StorageClass, nowMs: number): string {
  if (cls.type === "free") {
    return "Free";
  }
  if (cls.type === "auto") {
    return `Auto-remove in ${autoHoursLeft(cls.since, nowMs)}`;
  }
  return `Keep · ${KEEP_REASON_LABEL[cls.reason]}`;
}

export function classTone(cls: StorageClass): "free" | "auto" | "keep" {
  return cls.type;
}

export function classIcon(cls: StorageClass): IconName {
  if (cls.type === "free") {
    return "check";
  }
  if (cls.type === "auto") {
    return "clock";
  }
  return "shield";
}

/**
 * Hours until auto-remove, e.g. `5 h`.
 */
export function autoHoursLeft(sinceMs: number, nowMs: number): string {
  const left = sinceMs + AUTO_MS - nowMs;
  if (left <= 0) {
    return "0 h";
  }
  const hours = Math.max(1, Math.round(left / (60 * 60 * 1000)));
  return `${hours} h`;
}

/**
 * Relative modified / scanned copy: `now`, `5 min ago`, `2 d ago`.
 */
export function formatRelativeTime(atMs: number, nowMs: number): string {
  const delta = Math.max(0, nowMs - atMs);
  if (delta < 45_000) {
    return "now";
  }
  const minutes = Math.round(delta / 60_000);
  if (minutes < 60) {
    return `${minutes} min ago`;
  }
  const hours = Math.round(delta / 3_600_000);
  if (hours < 48) {
    return `${hours} h ago`;
  }
  const days = Math.round(delta / 86_400_000);
  return `${days} d ago`;
}

export function keepReasonOf(item: StorageItem): KeepReason | null {
  return item.class.type === "keep" ? item.class.reason : null;
}

export function needsTypedConfirm(item: StorageItem): boolean {
  const reason = keepReasonOf(item);
  return reason === "uncommitted" || reason === "unmerged";
}

export function canRemoveItem(item: StorageItem): boolean {
  return item.class.type !== "keep" || needsTypedConfirm(item);
}

/**
 * Toast after cleanup: `Freed X · N items kept (reason)`.
 */
export function cleanupToastText(outcome: CleanupOutcome): string {
  const freed = `Freed ${formatStorageSize(outcome.freed_bytes)}`;
  if (outcome.kept.length === 0) {
    return freed;
  }
  const reason = KEEP_REASON_LABEL[outcome.kept[0]!.reason];
  const noun = outcome.kept.length === 1 ? "item" : "items";
  return `${freed} · ${outcome.kept.length} ${noun} kept (${reason})`;
}

/**
 * Disk line: `61 GB free of 460 GB`.
 */
export function diskFreeOfTotal(freeBytes: number, totalBytes: number): string {
  return `${formatDiskGb(freeBytes)} free of ${formatDiskGb(totalBytes)}`;
}

function formatDiskGb(bytes: number): string {
  const gb = bytes / (1024 * 1024 * 1024);
  if (gb >= 10) {
    return `${Math.round(gb)} GB`;
  }
  return `${gb.toFixed(1)} GB`;
}

/**
 * Nested cache summary under a worktree row.
 */
export function worktreeSubLabel(item: StorageItem): string | null {
  if (item.children.length === 0) {
    return null;
  }
  const cacheBytes = item.children.reduce((sum, child) => sum + child.bytes, 0);
  const files = Math.max(0, item.bytes - cacheBytes);
  return `${formatStorageSize(files)} files · ${formatStorageSize(cacheBytes)} cache inside (${cacheClassText(item.children)})`;
}

/** What may happen to the caches: all free, all kept, or how much of them is free. */
function cacheClassText(caches: readonly StorageItem[]): string {
  const free = caches.filter((cache) => cache.class.type === "free");
  if (free.length === caches.length) {
    return "Free";
  }
  if (free.length === 0) {
    return "Keep";
  }
  const bytes = free.reduce((sum, cache) => sum + cache.bytes, 0);
  return `${formatStorageSize(bytes)} Free`;
}

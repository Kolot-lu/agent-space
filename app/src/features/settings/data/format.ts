import type { BackupReason } from "../../../generated";
import type { IconName } from "../../../ui";

const REASON_LABEL: Record<BackupReason, string> = {
  daily: "Daily",
  manual: "Manual",
  before_migration: "Before migration",
  before_restore: "Before restore",
  before_update: "Before update",
};

const REASON_ICON: Record<BackupReason, IconName> = {
  daily: "hourglass",
  manual: "check",
  before_migration: "list",
  before_restore: "history",
  before_update: "activity",
};

/**
 * Human label for a backup reason chip.
 */
export function backupReasonLabel(reason: BackupReason): string {
  return REASON_LABEL[reason];
}

/**
 * Icon for a backup reason chip.
 */
export function backupReasonIcon(reason: BackupReason): IconName {
  return REASON_ICON[reason];
}

/**
 * Formats a byte size as a short MB / KB / B label.
 */
export function formatByteSize(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) {
    return "0 B";
  }
  if (bytes < 1024) {
    return `${Math.round(bytes)} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${Math.round(bytes / 1024)} KB`;
  }
  const mb = bytes / (1024 * 1024);
  if (mb < 10) {
    return `${mb.toFixed(1)} MB`;
  }
  return `${Math.round(mb)} MB`;
}

/**
 * Local backup time: `Today HH:MM` or `Mon D HH:MM`.
 */
export function formatBackupWhen(
  createdAtUnix: number,
  nowMs: number = Date.now(),
): string {
  const date = new Date(createdAtUnix * 1000);
  const now = new Date(nowMs);
  const time = formatHm(date);
  if (sameCalendarDay(date, now)) {
    return `Today ${time}`;
  }
  const month = date.toLocaleString(undefined, { month: "short" });
  return `${month} ${date.getDate()} ${time}`;
}

function formatHm(date: Date): string {
  const hours = String(date.getHours()).padStart(2, "0");
  const minutes = String(date.getMinutes()).padStart(2, "0");
  return `${hours}:${minutes}`;
}

function sameCalendarDay(a: Date, b: Date): boolean {
  return (
    a.getFullYear() === b.getFullYear() &&
    a.getMonth() === b.getMonth() &&
    a.getDate() === b.getDate()
  );
}

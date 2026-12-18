import { countLabel } from "./plural";

/**
 * Local clock `HH:MM`, plus a short date when the day is not today.
 * `createdAt` is unix seconds.
 */
export function formatCheckpointTime(
  createdAt: number,
  nowMs: number = Date.now(),
): string {
  const date = new Date(createdAt * 1000);
  const hours = String(date.getHours()).padStart(2, "0");
  const minutes = String(date.getMinutes()).padStart(2, "0");
  const time = `${hours}:${minutes}`;
  const now = new Date(nowMs);
  if (
    date.getFullYear() === now.getFullYear() &&
    date.getMonth() === now.getMonth() &&
    date.getDate() === now.getDate()
  ) {
    return time;
  }
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${time} · ${date.getFullYear()}-${month}-${day}`;
}

/**
 * Detail line under a checkpoint label: `N file(s) · +A −R`, or `No changes`.
 */
export function checkpointDetailLine(args: {
  readonly files: number;
  readonly added: number;
  readonly removed: number;
}): string {
  if (args.files === 0) {
    return "No changes";
  }
  return `${countLabel(args.files, "file", "files")} · +${args.added} −${args.removed}`;
}

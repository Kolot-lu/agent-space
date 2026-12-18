import type { CommandProgress, CommandRun } from "../../../generated";

/** Done/total pair shared by short and long progress labels. */
function progressFraction(progress: CommandProgress): {
  readonly done: number;
  readonly total: string;
} {
  if (progress.type === "tests") {
    return {
      done: progress.passed + progress.failed + progress.skipped,
      total: progress.total != null ? String(progress.total) : "?",
    };
  }
  return {
    done: progress.done,
    total: progress.total != null ? String(progress.total) : "?",
  };
}

/**
 * Compact progress fraction for agent waiting lines (`12/40`).
 */
export function formatProgressShort(
  progress: CommandProgress | undefined,
): string | null {
  if (progress == null) {
    return null;
  }
  const { done, total } = progressFraction(progress);
  return `${done}/${total}`;
}

/**
 * Progress line for running commands (tests or builds).
 */
export function formatProgress(progress: CommandProgress | undefined): string | null {
  if (progress == null) {
    return null;
  }
  const { done, total } = progressFraction(progress);
  if (progress.type === "tests") {
    return `${done}/${total} ✓ ${progress.passed} ✗ ${progress.failed}`;
  }
  return `Compiling ${done}/${total} crates`;
}

/**
 * Percent for a progress bar, or null when unknown.
 */
export function progressPercent(
  progress: CommandProgress | undefined,
): number | null {
  if (progress == null) {
    return null;
  }
  if (progress.type === "tests") {
    if (progress.total == null || progress.total === 0) {
      return null;
    }
    const done = progress.passed + progress.failed + progress.skipped;
    return Math.round((done / progress.total) * 100);
  }
  if (progress.total == null || progress.total === 0) {
    return null;
  }
  return Math.round((progress.done / progress.total) * 100);
}

/**
 * Elapsed or duration between two unix-ms timestamps.
 */
export function formatDurationMs(ms: number): string {
  const totalSec = Math.max(0, Math.floor(ms / 1000));
  const hours = Math.floor(totalSec / 3600);
  const minutes = Math.floor((totalSec % 3600) / 60);
  const seconds = totalSec % 60;
  if (hours > 0) {
    return `${hours}h ${minutes}m ${seconds}s`;
  }
  if (minutes > 0) {
    return `${minutes}m ${String(seconds).padStart(2, "0")}s`;
  }
  return `${seconds}s`;
}

/**
 * Elapsed since `startedAt`, using `now` (defaults to Date.now).
 */
export function formatElapsed(
  startedAt: number | undefined,
  now: number = Date.now(),
): string {
  if (startedAt == null) {
    return "—";
  }
  return formatDurationMs(now - startedAt);
}

/**
 * Duration of a finished run.
 */
export function formatRunDuration(run: CommandRun): string {
  if (run.started_at == null || run.finished_at == null) {
    return "—";
  }
  return formatDurationMs(run.finished_at - run.started_at);
}

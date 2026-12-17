import type {
  AgentId,
  CommandClass,
  CommandProgress,
  CommandRun,
  CommandStatus,
  Killer,
  ProjectId,
  QueueReason,
} from "../../generated";

export type ExitPillKind = "success" | "failed" | "killed" | "cancelled";

export type ExitPillView = {
  readonly kind: ExitPillKind;
  readonly label: string;
};

const CLASS_LABEL: Record<CommandClass, string> = {
  test: "Test",
  e2e: "E2E",
  build: "Build",
  server: "Server",
  other: "Other",
};

/**
 * Human label for a command class chip.
 */
export function classLabel(cls: CommandClass): string {
  return CLASS_LABEL[cls];
}

/**
 * Joins argv for mono display.
 */
export function formatArgv(argv: readonly string[]): string {
  return argv.join(" ");
}

/**
 * Truncates argv to the program and its first argument (e.g. `cargo test`).
 */
export function shortArgv(argv: readonly string[]): string {
  if (argv.length === 0) {
    return "";
  }
  if (argv.length === 1) {
    return argv[0]!;
  }
  return `${argv[0]} ${argv[1]}`;
}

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
 * Plain-language queue wait reason.
 */
export function formatQueueReason(reason: QueueReason): string {
  switch (reason.type) {
    case "heavy_cap":
      return `${reason.running} of ${reason.cap} heavy running`;
    case "memory":
      return `RAM ${reason.used_percent} %`;
    case "load":
      return `CPU ${reason.load_percent} %`;
    default: {
      const _exhaustive: never = reason;
      return _exhaustive;
    }
  }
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

/**
 * Exit / result pill for a finished status.
 */
export function exitPill(status: CommandStatus): ExitPillView | null {
  switch (status.type) {
    case "exited":
      return status.code === 0
        ? { kind: "success", label: `Success · ${status.code}` }
        : { kind: "failed", label: `Failed · ${status.code}` };
    case "failed":
      return { kind: "failed", label: "Failed" };
    case "killed":
      return { kind: "killed", label: "Killed" };
    case "cancelled":
      return { kind: "cancelled", label: "Cancelled" };
    default:
      return null;
  }
}

/**
 * Note under a finished row (kill reason, failure message, or empty).
 */
export function finishedNote(
  status: CommandStatus,
  agentName: (id: AgentId) => string,
): string {
  switch (status.type) {
    case "killed":
      return `Killed by ${killerLabel(status.by, agentName)}: ${status.reason}`;
    case "failed":
      return status.message;
    case "cancelled":
      return `Cancelled by ${killerLabel(status.by, agentName)}`;
    default:
      return "";
  }
}

/**
 * Who stopped a command, in plain words.
 */
export function killerLabel(
  by: Killer,
  agentName: (id: AgentId) => string,
): string {
  switch (by.type) {
    case "user":
      return "you";
    case "guard":
      return "memory guard";
    case "coordinator": {
      const id = killerAgentId(by);
      return id != null ? agentName(id) : "coordinator";
    }
    case "agent": {
      const id = killerAgentId(by);
      return id != null ? agentName(id) : "agent";
    }
    default: {
      const _exhaustive: never = by;
      return _exhaustive;
    }
  }
}

/**
 * Extracts an agent id from a Killer wire value (newtype tag is opaque in TS).
 */
function killerAgentId(by: Killer): AgentId | null {
  if (typeof by !== "object" || by == null) {
    return null;
  }
  const record = by as Record<string, unknown>;
  if (typeof record.id === "string") {
    return record.id;
  }
  for (const [key, value] of Object.entries(record)) {
    if (key !== "type" && typeof value === "string") {
      return value;
    }
  }
  return null;
}

/**
 * Formats peak RSS for the running table.
 */
export function formatRssBytes(bytes: number | undefined): string {
  if (bytes == null) {
    return "—";
  }
  const gb = bytes / (1024 * 1024 * 1024);
  if (gb >= 1) {
    return `${gb.toFixed(1)} GB`;
  }
  const mb = bytes / (1024 * 1024);
  return `${Math.round(mb)} MB`;
}

/**
 * Used RAM summary like "15 of 32 GB".
 */
export function formatRamUsedOfTotal(
  usedPercent: number,
  totalBytes: number,
): string {
  const totalGb = totalBytes / (1024 * 1024 * 1024);
  const usedGb = (totalGb * usedPercent) / 100;
  const totalLabel =
    totalGb >= 10 ? String(Math.round(totalGb)) : totalGb.toFixed(0);
  return `${Math.round(usedGb)} of ${totalLabel} GB`;
}

/**
 * Short fallback when a name is unknown (first 8 chars of the id).
 */
export function shortId(id: ProjectId | AgentId): string {
  return id.length <= 8 ? id : id.slice(0, 8);
}

/**
 * Clock time for when a run finished.
 */
export function formatEndedAt(finishedAt: number | undefined): string {
  if (finishedAt == null) {
    return "";
  }
  const date = new Date(finishedAt);
  const hours = String(date.getHours()).padStart(2, "0");
  const minutes = String(date.getMinutes()).padStart(2, "0");
  return `${hours}:${minutes}`;
}

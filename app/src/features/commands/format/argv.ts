import type { AgentId, CommandClass, ProjectId, QueueReason } from "../../../generated";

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

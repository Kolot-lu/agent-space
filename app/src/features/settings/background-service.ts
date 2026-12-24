import type { DaemonRunInfo, QuitChoice } from "../../api";
import type { PendingWork } from "../../generated";

/** The service's state: running, being stopped or started, or stopped by the user. */
export type BackgroundServiceState = "running" | "stopping" | "stopped" | "starting";

/**
 * What the Background service card reads and does; the shell's background session
 * provides it.
 */
export type BackgroundServiceModel = {
  readonly run: () => DaemonRunInfo | null;
  readonly service: () => BackgroundServiceState;
  readonly sidecar: () => boolean | null;
  readonly choice: () => QuitChoice;
  readonly stopConfirm: () => { readonly work: PendingWork } | null;
  readonly error: () => string | null;
  readonly setChoice: (choice: QuitChoice) => Promise<void>;
  readonly refreshSidecar: () => Promise<void>;
  readonly requestStopService: () => Promise<void>;
  readonly confirmStopService: () => Promise<void>;
  readonly cancelStopService: () => void;
  readonly startService: () => Promise<void>;
};

export const QUIT_CHOICE_OPTIONS: readonly { value: QuitChoice; label: string }[] = [
  { value: "ask", label: "Ask" },
  { value: "keep", label: "Keep running" },
  { value: "stop", label: "Stop" },
];

/** Who started the daemon. */
export function startedByLabel(run: DaemonRunInfo | null): string {
  switch (run?.startedBy) {
    case "app":
      return "This app";
    case "service":
      return "System service";
    case "manual":
      return "Terminal (kas serve)";
    default:
      return "Unknown";
  }
}

/** Uptime like "3 h 12 min", "12 min" or "under a minute". */
export function uptimeLabel(startedAtMs: number | null, nowMs: number): string {
  if (startedAtMs == null) {
    return "unknown";
  }
  const minutes = Math.floor(Math.max(0, nowMs - startedAtMs) / 60_000);
  if (minutes < 1) {
    return "under a minute";
  }
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  if (hours === 0) {
    return `${rest} min`;
  }
  return rest === 0 ? `${hours} h` : `${hours} h ${rest} min`;
}

/** Status word and dot tone for the card header row. */
export function serviceStatus(
  state: BackgroundServiceState,
  connected: boolean,
): { label: string; tone: string } {
  if (state === "stopping") {
    return { label: "Stopping…", tone: "bg-s-wait" };
  }
  if (state === "starting") {
    return { label: "Starting…", tone: "bg-s-wait" };
  }
  if (state === "stopped") {
    return { label: "Stopped", tone: "bg-s-idle" };
  }
  return connected
    ? { label: "Running", tone: "bg-s-run" }
    : { label: "Not running", tone: "bg-s-fail" };
}

/** Agents a stop would end: working, queued to start, or waiting for a provider limit. */
export function workAgents(work: PendingWork): number {
  return work.working_agents + work.queued_starts + work.waiting_for_limit;
}

/** Every pending item (an update being installed counts as one); 0 when a stop ends nothing. */
export function workTotal(work: PendingWork): number {
  return workAgents(work) + work.commands + work.merges + (work.updating ? 1 : 0);
}

const plural = (count: number, one: string): string =>
  count === 1 ? `1 ${one}` : `${count} ${one}s`;

/**
 * "2 agents and 1 command are working", "An update is being installed", or both joined;
 * "Work is in progress" when nothing is counted.
 */
export function workSummary(work: PendingWork): string {
  const items = itemSummary(work);
  if (!work.updating) {
    return items ?? "Work is in progress";
  }
  return items == null ? "An update is being installed" : `${items}; an update is being installed`;
}

function itemSummary(work: PendingWork): string | null {
  const parts = [
    [workAgents(work), "agent"],
    [work.commands, "command"],
    [work.merges, "merge"],
  ] as const;
  const named = parts.filter(([count]) => count > 0).map(([count, one]) => plural(count, one));
  if (named.length === 0) {
    return null;
  }
  const list =
    named.length === 1 ? named[0]! : `${named.slice(0, -1).join(", ")} and ${named.at(-1)!}`;
  const count = workAgents(work) + work.commands + work.merges;
  return `${list} ${count === 1 ? "is" : "are"} working`;
}

import type { DaemonStartedBy, PendingWork, ServerMessage } from "../generated";
import type { DaemonClient } from "./client";
import { defaultControlUrl } from "./constants";
import { probeWebSocket } from "./daemon-probe";
import { DaemonError } from "./errors";
import { expectOutput } from "./expect-output";

/** How the connected daemon was started (welcome frame); null fields on older daemons. */
export type DaemonRunInfo = {
  readonly startedBy: DaemonStartedBy | null;
  readonly startedAtMs: number | null;
};

/** The run info of a welcome frame. */
export function runInfoOf(welcome: Extract<ServerMessage, { type: "welcome" }>): DaemonRunInfo {
  return {
    startedBy: welcome.started_by ?? null,
    startedAtMs: welcome.started_at_ms ?? null,
  };
}

/** Result of asking the daemon to stop. */
export type StopDaemonResult = "stopped" | "busy";

/**
 * Asks the daemon to shut down (`shutdown`). Without `force` any pending work (agents, commands,
 * merges) makes it answer `busy`; with `force` it stops the working agents first. Other
 * failures throw.
 */
export async function stopDaemon(
  client: DaemonClient,
  force: boolean,
): Promise<StopDaemonResult> {
  const outcome = await client.request({ type: "shutdown", force });
  if (outcome.status === "failure" && outcome.error.code === "busy") {
    return "busy";
  }
  expectOutput(outcome, "done", "shutdown");
  return "stopped";
}

/** Keeps an app-started daemon running after the app quits (`set_keep_running`). */
export async function keepDaemonRunning(client: DaemonClient, keep: boolean): Promise<void> {
  const outcome = await client.request({ type: "set_keep_running", keep_running: keep });
  expectOutput(outcome, "done", "set_keep_running");
}

/** No work at all. */
export const NO_PENDING_WORK: PendingWork = {
  working_agents: 0,
  queued_starts: 0,
  waiting_for_limit: 0,
  commands: 0,
  merges: 0,
  updating: false,
};

/**
 * Work a stop would end, as the daemon counts it (`get_pending_work`): the same check that
 * makes a non-forced `shutdown` answer `busy`.
 */
export async function getPendingWork(client: DaemonClient): Promise<PendingWork> {
  const outcome = await client.request({ type: "get_pending_work" });
  return expectOutput(outcome, "pending_work", "get_pending_work").work;
}

/** True for the error a request gets when the daemon is gone. */
export function isDaemonGone(error: unknown): boolean {
  return (
    error instanceof DaemonError &&
    (error.kind === "not_reachable" ||
      error.kind === "disconnected" ||
      error.kind === "request_timeout")
  );
}

/** True while the `kas connect` sidecar answers on its default address. */
export function isSidecarRunning(): Promise<boolean> {
  return probeWebSocket(defaultControlUrl(), undefined);
}

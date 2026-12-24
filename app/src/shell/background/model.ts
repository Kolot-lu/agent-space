import type { DaemonRunInfo, QuitChoice } from "../../api";
import { formatClockHm } from "../../ui";

/** What quitting the app does with the local daemon. */
export type QuitPlan =
  /** Quit and leave the daemon alone (not ours, or already gone). */
  | "quit"
  /** Nothing is working: stop the daemon, then quit. */
  | "stop"
  /** Work is pending: ask the user. */
  | "ask"
  /** Work is pending and the stored choice keeps it running. */
  | "keep"
  /** Work is pending and the stored choice stops it. */
  | "stop_agents";

export type QuitInput = {
  readonly run: DaemonRunInfo | null;
  readonly connected: boolean;
  /** Pending work items (see {@link workTotal}). */
  readonly working: number;
  readonly choice: QuitChoice;
};

/** A daemon started earlier than this before the app counts as having run without it. */
const RAN_WITHOUT_APP_GRACE_MS = 5_000;

/** True when the app started this daemon (and so may stop it on quit). */
export function appOwnsDaemon(run: DaemonRunInfo | null): boolean {
  return run?.startedBy === "app";
}

/** Decides what a quit does, from who started the daemon and what it is doing. */
export function planQuit(input: QuitInput): QuitPlan {
  if (!input.connected || !appOwnsDaemon(input.run)) {
    return "quit";
  }
  if (input.working === 0) {
    return "stop";
  }
  if (input.choice === "keep") {
    return "keep";
  }
  return input.choice === "stop" ? "stop_agents" : "ask";
}

/** True when the daemon was already running well before this app started. */
export function ranWithoutApp(run: DaemonRunInfo | null, appStartMs: number): boolean {
  const started = run?.startedAtMs ?? null;
  return started != null && started < appStartMs - RAN_WITHOUT_APP_GRACE_MS;
}

/** "N agents" with the right plural. */
export function agentCountLabel(count: number): string {
  return count === 1 ? "1 agent" : `${count} agents`;
}

/** Top bar label for a daemon the app found running in the background. */
export function backgroundLabel(sinceMs: number, agents: number): string {
  const since = `Running in background since ${formatClockHm(sinceMs)}`;
  return agents > 0 ? `${since} · ${agentCountLabel(agents)}` : since;
}

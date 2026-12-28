import type { AgentId, CommandRun } from "../../generated";
import {
  formatElapsed,
  formatProgressShort,
  formatQueueReason,
  shortArgv,
} from "./format";

export type AgentCommandHintKind = "running" | "waiting";

/**
 * Structured waiting / running line for an agent row or detail header.
 */
export type AgentCommandHint = {
  readonly kind: AgentCommandHintKind;
  readonly argvShort: string;
  /** Progress, elapsed, or queue position (+ optional reason). */
  readonly detail: string;
  /** Full plain text, e.g. `running: cargo test · 12/40`. */
  readonly text: string;
  /** The run shares the device with a heavy command. */
  readonly beside?: boolean;
};

export type AgentCommandHintOptions = {
  /** Append queue reason (RAM / CPU / heavy cap) when queued. Default true. */
  readonly includeReason?: boolean;
  /** Clock for elapsed formatting. Defaults to Date.now(). */
  readonly now?: number;
  /** Short commands running beside the heavy ones, for the queue reason. */
  readonly runningLight?: number;
};

/**
 * Picks the agent's most relevant active run: any running first, else the
 * queued run with the lowest position.
 */
export function selectAgentActiveRun(
  runs: readonly CommandRun[],
  agentId: AgentId,
): CommandRun | null {
  let running: CommandRun | null = null;
  let queued: CommandRun | null = null;
  let queuedPosition = Number.POSITIVE_INFINITY;
  for (const run of runs) {
    if (run.agent !== agentId) {
      continue;
    }
    if (run.status.type === "running") {
      if (running == null || startedAt(run) > startedAt(running)) {
        running = run;
      }
      continue;
    }
    if (run.status.type === "queued") {
      if (run.status.position < queuedPosition) {
        queued = run;
        queuedPosition = run.status.position;
      }
    }
  }
  return running ?? queued;
}

/**
 * Builds the short waiting / running hint for a run, or null when inactive.
 */
export function agentCommandHint(
  run: CommandRun,
  options: AgentCommandHintOptions = {},
): AgentCommandHint | null {
  const argvShort = shortArgv(run.argv);
  if (run.status.type === "running") {
    const progress = formatProgressShort(run.progress);
    const detail =
      progress ?? formatElapsed(run.started_at, options.now ?? Date.now());
    return { ...buildHint("running", argvShort, detail), ...besideOf(run) };
  }
  if (run.status.type === "queued") {
    let detail = `queued #${run.status.position}`;
    const includeReason = options.includeReason !== false;
    if (includeReason) {
      detail = `${detail} · ${formatQueueReason(run.status.reason, options.runningLight)}`;
    }
    return buildHint("waiting", argvShort, detail);
  }
  return null;
}

/**
 * Selector + formatter for an agent id against a run list.
 */
export function agentCommandHintFor(
  runs: readonly CommandRun[],
  agentId: AgentId,
  options: AgentCommandHintOptions = {},
): AgentCommandHint | null {
  const run = selectAgentActiveRun(runs, agentId);
  return run != null ? agentCommandHint(run, options) : null;
}

function besideOf(run: CommandRun): { readonly beside?: boolean } {
  return run.light_lane === true ? { beside: true } : {};
}

function buildHint(
  kind: AgentCommandHintKind,
  argvShort: string,
  detail: string,
): AgentCommandHint {
  const prefix = kind === "running" ? "running" : "waiting";
  const command = argvShort !== "" ? argvShort : "command";
  return {
    kind,
    argvShort: command,
    detail,
    text: `${prefix}: ${command} · ${detail}`,
  };
}

function startedAt(run: CommandRun): number {
  return run.started_at ?? run.queued_at;
}

import type { Agent, AgentId, CommandRun, ProjectId } from "../../generated";
import { isFinishedStatus } from "../commands";
import { sortAgents } from "./sort-agents";
import { projectTokens } from "./token-format";

/** Counts for the Agents summary tile. */
export type AgentsSummary = {
  readonly total: number;
  readonly running: number;
  readonly waiting: number;
  readonly paused: number;
  readonly tokens: number;
};

/** Running, waiting (permission or limit) and paused agents of a project. */
export function agentsSummary(agents: readonly Agent[]): AgentsSummary {
  let running = 0;
  let waiting = 0;
  let paused = 0;
  for (const agent of agents) {
    const type = agent.status.type;
    if (type === "running" || type === "starting") {
      running += 1;
    } else if (type === "waiting_permission" || type === "waiting_limit") {
      waiting += 1;
    } else if (type === "paused" || type === "pausing") {
      paused += 1;
    }
  }
  return { total: agents.length, running, waiting, paused, tokens: projectTokens(agents) };
}

/** "2 running · 1 waiting · 1 paused", skipping zero parts. */
export function agentsSummaryDetail(summary: AgentsSummary): string {
  const parts: string[] = [];
  if (summary.running > 0) parts.push(`${summary.running} running`);
  if (summary.waiting > 0) parts.push(`${summary.waiting} waiting`);
  if (summary.paused > 0) parts.push(`${summary.paused} paused`);
  return parts.length === 0 ? "none working" : parts.join(" · ");
}

/** Running and queued commands of one project. */
export function projectCommandCounts(
  runs: readonly CommandRun[],
  project: ProjectId,
): { readonly running: number; readonly queued: number } {
  let running = 0;
  let queued = 0;
  for (const run of runs) {
    if (run.project !== project) continue;
    if (run.status.type === "running") running += 1;
    if (run.status.type === "queued") queued += 1;
  }
  return { running, queued };
}

/** Commands of one agent: running, then queued by position, then the newest finished. */
export function agentRuns(
  runs: readonly CommandRun[],
  agent: AgentId,
  finishedLimit = 5,
): CommandRun[] {
  const own = runs.filter((run) => run.agent === agent);
  const running = own.filter((run) => run.status.type === "running");
  const queued = own
    .filter((run) => run.status.type === "queued")
    .sort((a, b) => queuePosition(a) - queuePosition(b));
  const finished = own
    .filter((run) => isFinishedStatus(run.status))
    .sort((a, b) => (b.finished_at ?? b.queued_at) - (a.finished_at ?? a.queued_at))
    .slice(0, finishedLimit);
  return [...running, ...queued, ...finished];
}

function queuePosition(run: CommandRun): number {
  return run.status.type === "queued" ? run.status.position : Number.MAX_SAFE_INTEGER;
}

/** Agent shown in the commands panel: the chosen one, else the first in sidebar order. */
export function commandsPanelAgent(
  agents: readonly Agent[],
  chosen: AgentId | null,
): Agent | null {
  const ordered = sortAgents(agents);
  return ordered.find((agent) => agent.id === chosen) ?? ordered[0] ?? null;
}

import type { Agent, AgentId, LimitState } from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Lists active provider limits (`list_limits`).
 */
export async function listLimits(client: DaemonClient): Promise<LimitState[]> {
  const outcome = await client.request({ type: "list_limits" });
  return expectOutput(outcome, "limits", "list_limits").limits;
}

/**
 * Resumes one waiting agent without waiting for the timer (`resume_agent_now`).
 */
export async function resumeAgentNow(
  client: DaemonClient,
  agent: AgentId,
): Promise<Agent> {
  const outcome = await client.request({ type: "resume_agent_now", agent });
  return expectOutput(outcome, "agent", "resume_agent_now").agent;
}

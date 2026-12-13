import type { Agent, AgentId, ProjectId } from "../generated";
import type { DaemonClient } from "./client";
import { DaemonError } from "./errors";

/**
 * Lists agents for a project (`list_agents`).
 */
export async function listAgents(
  client: DaemonClient,
  project: ProjectId,
): Promise<Agent[]> {
  const outcome = await client.request({ type: "list_agents", project });
  if (outcome.status === "failure") {
    throw DaemonError.fromApiError(outcome.error);
  }
  if (outcome.output.type !== "agents") {
    throw new DaemonError(
      "internal",
      `unexpected list_agents outcome: ${outcome.output.type}`,
    );
  }
  return outcome.output.agents;
}

/**
 * Pauses a live agent turn (`pause_agent`).
 */
export async function pauseAgent(
  client: DaemonClient,
  agent: AgentId,
): Promise<Agent> {
  return expectAgent(await client.request({ type: "pause_agent", agent }), "pause_agent");
}

/**
 * Resumes a paused agent (`resume_agent`).
 */
export async function resumeAgent(
  client: DaemonClient,
  agent: AgentId,
): Promise<Agent> {
  return expectAgent(await client.request({ type: "resume_agent", agent }), "resume_agent");
}

/**
 * Stops an agent and closes its session (`stop_agent`).
 */
export async function stopAgent(
  client: DaemonClient,
  agent: AgentId,
): Promise<Agent> {
  return expectAgent(await client.request({ type: "stop_agent", agent }), "stop_agent");
}

/**
 * Sends prompt text to an agent (`send_input`).
 */
export async function sendInput(
  client: DaemonClient,
  agent: AgentId,
  text: string,
): Promise<void> {
  const outcome = await client.request({ type: "send_input", agent, text });
  if (outcome.status === "failure") {
    throw DaemonError.fromApiError(outcome.error);
  }
  if (outcome.output.type !== "done") {
    throw new DaemonError(
      "internal",
      `unexpected send_input outcome: ${outcome.output.type}`,
    );
  }
}

function expectAgent(
  outcome: Awaited<ReturnType<DaemonClient["request"]>>,
  command: string,
): Agent {
  if (outcome.status === "failure") {
    throw DaemonError.fromApiError(outcome.error);
  }
  if (outcome.output.type !== "agent") {
    throw new DaemonError(
      "internal",
      `unexpected ${command} outcome: ${outcome.output.type}`,
    );
  }
  return outcome.output.agent;
}

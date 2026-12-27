import {
  getPendingWork,
  isBusyAgentStatus,
  isDaemonGone,
  listAgents,
  listProjects,
  probeWebSocket,
  stopAgent,
  type DaemonClient,
} from "../../api";
import { workTotal } from "../../features/settings";
import type { Agent, AgentId, PendingWork, Project, ProjectId } from "../../generated";

export type RestartFlowApis = {
  readonly listProjects: (client: DaemonClient) => Promise<Project[]>;
  readonly listAgents: (
    client: DaemonClient,
    project: ProjectId,
  ) => Promise<Agent[]>;
  readonly stopAgent: (client: DaemonClient, agent: AgentId) => Promise<Agent>;
  readonly pendingWork: (client: DaemonClient) => Promise<PendingWork>;
  /** True while something accepts connections at the client's daemon address. */
  readonly isReachable: (client: DaemonClient) => Promise<boolean>;
};

/** Lists every agent across all projects. */
export async function listAllAgents(
  client: DaemonClient,
  apis: Pick<RestartFlowApis, "listProjects" | "listAgents">,
): Promise<Agent[]> {
  const projects = await apis.listProjects(client);
  const all: Agent[] = [];
  for (const project of projects) {
    const agents = await apis.listAgents(client, project.id);
    all.push(...agents);
  }
  return all;
}

/** Stops only agents whose status blocks daemon shutdown. */
export async function stopBusyAgents(
  client: DaemonClient,
  apis: RestartFlowApis,
): Promise<void> {
  const agents = await listAllAgents(client, apis);
  for (const agent of agents) {
    if (isBusyAgentStatus(agent.status)) {
      await apis.stopAgent(client, agent.id);
    }
  }
}

/** `free`: a restart would be accepted. `unknown`: the daemon could not be asked. */
export type RestartReadiness = "free" | "working" | "unknown";

/**
 * Whether a plain shutdown would be accepted. Idle agents are not enough: commands, merges and
 * queued starts block it too. A failed request is not proof that the daemon is gone (the client
 * may still be connecting, or the daemon is slow or ignores the command), so only a daemon that
 * no longer accepts connections counts as `free`: the reconnect then starts the current one.
 */
export async function restartReadiness(
  client: DaemonClient,
  apis: Pick<RestartFlowApis, "pendingWork" | "isReachable">,
): Promise<RestartReadiness> {
  try {
    return workTotal(await apis.pendingWork(client)) === 0 ? "free" : "working";
  } catch (error) {
    if (!isDaemonGone(error)) {
      return "unknown";
    }
    return (await apis.isReachable(client)) ? "unknown" : "free";
  }
}

/** Default API wiring for production. */
export function defaultRestartFlowApis(): RestartFlowApis {
  return {
    listProjects,
    listAgents,
    stopAgent,
    pendingWork: getPendingWork,
    isReachable: (client) => probeWebSocket(client.url, undefined),
  };
}

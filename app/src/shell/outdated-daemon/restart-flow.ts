import {
  isBusyAgentStatus,
  listAgents,
  listProjects,
  stopAgent,
  type DaemonClient,
} from "../../api";
import type { Agent, AgentId, Project, ProjectId } from "../../generated";

export type RestartFlowApis = {
  readonly listProjects: (client: DaemonClient) => Promise<Project[]>;
  readonly listAgents: (
    client: DaemonClient,
    project: ProjectId,
  ) => Promise<Agent[]>;
  readonly stopAgent: (client: DaemonClient, agent: AgentId) => Promise<Agent>;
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

/** Default API wiring for production. */
export function defaultRestartFlowApis(): RestartFlowApis {
  return { listProjects, listAgents, stopAgent };
}

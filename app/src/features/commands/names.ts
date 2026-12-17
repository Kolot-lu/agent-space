import type { Agent, AgentId, Project, ProjectId } from "../../generated";
import { shortId } from "./format";

/**
 * Resolves a project display name from already-loaded projects.
 */
export function projectName(
  id: ProjectId,
  projects: readonly Project[] | null | undefined,
): string {
  const found = projects?.find((project) => project.id === id);
  return found?.name ?? shortId(id);
}

/**
 * Resolves an agent display name from already-loaded agents.
 */
export function agentName(
  id: AgentId | undefined,
  agents: readonly Agent[] | null | undefined,
): string {
  if (id == null) {
    return "you";
  }
  const found = agents?.find((agent) => agent.id === id);
  return found?.name ?? shortId(id);
}

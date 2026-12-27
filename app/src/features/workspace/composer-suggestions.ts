import { computed, effect, signal } from "nsh";
import { listRepoFiles, type DaemonClient } from "../../api";
import { listSkills } from "../../api/tooling";
import type { Agent, ProjectId } from "../../generated";
import type { CommandEntry, SuggestionSources } from "../../ui";
import { mapAgentStatus } from "./agent-status";

/** How many repository files one `@` lookup asks for. */
const FILE_LIMIT = 8;

export type ComposerSourcesInput = {
  readonly client: () => DaemonClient | undefined;
  readonly project: () => ProjectId | undefined;
  /** Agents the person may mention, the one being addressed included. */
  readonly agents: () => readonly Agent[];
};

/**
 * What `@` (agents, files of the project's primary repository) and `/` (the project's
 * enabled skills) offer in a chat composer.
 */
export function createComposerSources(input: ComposerSourcesInput): SuggestionSources {
  const skills = signal<readonly CommandEntry[]>([]);
  // By value: a save of the addressed agent must not read the skills again.
  const projectId = computed(() => input.project() ?? null);
  effect(() => {
    const client = input.client();
    const project = projectId();
    if (client == null || project == null) {
      // Written after this run: the effect must not write a signal itself.
      queueMicrotask(() => skills.set([]));
      return;
    }
    void listSkills(client, project)
      .then((rows) =>
        skills.set(
          rows
            .filter((skill) => skill.enabled)
            .map((skill) => ({ name: skill.name, description: skill.description })),
        ),
      )
      .catch(() => skills.set([]));
  });
  return {
    agents: () =>
      // The list may name removed agents too; they cannot be addressed.
      input.agents().filter((agent) => agent.removed_at == null).map((agent) => ({
        id: agent.id,
        name: agent.name,
        status: mapAgentStatus(agent.status).label,
      })),
    searchFiles: (query) => {
      const client = input.client();
      const project = input.project();
      if (client == null || project == null) {
        return Promise.resolve([]);
      }
      return listRepoFiles(client, project, query, FILE_LIMIT);
    },
    commands: () => skills(),
  };
}

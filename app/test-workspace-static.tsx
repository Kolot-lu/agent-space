import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { Agent, AgentId } from "./src/generated";
import {
  AgentDetail,
  AgentsSidebar,
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  sortAgents,
} from "./src/features/workspace";

/**
 * Static workspace UI (no daemon): sidebar order + button enablement.
 */
function Harness() {
  const ordered = sortAgents(SAMPLE_AGENTS);
  const selectedId = signal<AgentId | null>(ordered[0]?.id ?? null);
  const selected = (): Agent | null => {
    const id = selectedId();
    return ordered.find((a) => a.id === id) ?? null;
  };
  return (
    <View class="flex-1 flex-row">
      <AgentsSidebar
        projectName={SAMPLE_WORKSPACE_PROJECT.name}
        agents={ordered}
        selectedId={selectedId()}
        onSelect={(agent) => selectedId.set(agent.id)}
      />
      <AgentDetail agent={selected()} />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));

import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { Agent } from "../src/generated";
import {
  AgentDetail,
  AgentsSidebar,
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  sortAgents,
  type WorkspaceSelection,
} from "../src/features/workspace";

/**
 * Static workspace UI (no daemon): sidebar order + button enablement.
 */
function Harness() {
  const ordered = sortAgents(SAMPLE_AGENTS);
  const selection = signal<WorkspaceSelection>({
    type: "agent",
    id: ordered[0]!.id,
  });
  const agentsExpanded = signal(true);
  const selected = (): Agent | null => {
    const sel = selection();
    if (sel.type !== "agent") {
      return null;
    }
    return ordered.find((a) => a.id === sel.id) ?? null;
  };
  return (
    <View class="flex-1 flex-row">
      <AgentsSidebar
        projectName={SAMPLE_WORKSPACE_PROJECT.name}
        agents={ordered}
        selection={selection()}
        agentsExpanded={agentsExpanded()}
        onAgentsExpandedChange={(expanded) => agentsExpanded.set(expanded)}
        onSelectFeed={() => selection.set({ type: "feed" })}
        onSelect={(agent) => selection.set({ type: "agent", id: agent.id })}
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

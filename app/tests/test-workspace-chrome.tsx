import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import {
  AgentsSidebar,
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  sortAgents,
  type WorkspaceSelection,
} from "../src/features/workspace";

/**
 * Project view: sidebar brand + footer links; no floating top bar.
 */
function Harness() {
  const ordered = sortAgents(SAMPLE_AGENTS);
  const selection = signal<WorkspaceSelection>({ type: "feed" });
  const agentsExpanded = signal(true);
  return (
    <View testID="workspace-chrome-root" class="flex-1 bg-background flex-row">
      <AgentsSidebar
        project={SAMPLE_WORKSPACE_PROJECT}
        agents={ordered}
        selection={selection()}
        agentsExpanded={agentsExpanded()}
        onAgentsExpandedChange={(expanded) => agentsExpanded.set(expanded)}
        onNavigate={(target) => selection.set({ type: target })}
        onSelect={(agent) => selection.set({ type: "agent", id: agent.id })}
        onSelectProjects={() => {}}
        onSelectCommands={() => {}}
        onSelectAppSettings={() => {}}
        onSelectProviders={() => {}}
      />
      <View class="flex-1" />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));

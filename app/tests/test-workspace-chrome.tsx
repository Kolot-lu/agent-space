import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import {
  AgentsSidebar,
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  sortAgents,
  type WorkspaceSelection,
} from "../src/features/workspace";
import { TopBar } from "../src/shell/top-bar";

/**
 * Workspace shell: top bar without brand (sidebar carries the mark and name).
 */
function Harness() {
  const ordered = sortAgents(SAMPLE_AGENTS);
  const selection = signal<WorkspaceSelection>({ type: "feed" });
  const agentsExpanded = signal(true);
  return (
    <View class="flex-1 bg-background">
      <TopBar
        screen="workspace"
        status="open"
        detail="daemon test"
        showBrand={false}
        devMode
        showProjects={false}
        onDoctor={() => {}}
        onSettings={() => {}}
        onGallery={() => {}}
        onProjects={() => {}}
      />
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
      </View>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));

import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { Agent, Task } from "../src/generated";
import {
  AgentsSidebar,
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  sortAgents,
  type WorkspaceSelection,
} from "../src/features/workspace";
import { QuickSwitcher } from "../src/features/switcher";
import { bindWorkspaceShortcuts } from "../src/features/workspace/workspace-shortcuts";

function emptySpec(): Task["spec"] {
  return { description: "", steps: [], files: [], acceptance: [] };
}

const SAMPLE_TASKS: readonly Task[] = [
  {
    id: "11111111-1111-4111-8111-111111111101",
    project_id: SAMPLE_WORKSPACE_PROJECT.id,
    title: "Orders API",
    spec: emptySpec(),
    role: "backend",
    status: { type: "in_progress" },
    depends_on: [],
    active_ms: 0,
  },
  {
    id: "11111111-1111-4111-8111-111111111102",
    project_id: SAMPLE_WORKSPACE_PROJECT.id,
    title: "Checkout UI",
    spec: emptySpec(),
    role: "frontend",
    status: { type: "todo" },
    depends_on: [],
    active_ms: 0,
  },
];

/**
 * Sidebar expand/collapse, quick switcher and number shortcuts.
 */
function Harness() {
  const ordered = sortAgents(SAMPLE_AGENTS);
  const selection = signal<WorkspaceSelection>({ type: "feed" });
  const agentsExpanded = signal(true);
  const switcherOpen = signal(false);
  const selectedName = signal("feed");

  function selectAgent(agent: Agent): void {
    if (agent.kind === "coordinator") {
      selection.set({ type: "feed" });
      selectedName.set("feed");
      return;
    }
    selection.set({ type: "agent", id: agent.id });
    selectedName.set(agent.name);
  }

  bindWorkspaceShortcuts({
    toggleSwitcher: () => switcherOpen.set(!switcherOpen()),
    selectAgent,
    agents: () => ordered,
  });

  return (
    <View testID="agent-nav-root" class="flex-1 flex-row">
      <AgentsSidebar
        projectName={SAMPLE_WORKSPACE_PROJECT.name}
        agents={ordered}
        selection={selection()}
        agentsExpanded={agentsExpanded()}
        onAgentsExpandedChange={(expanded) => agentsExpanded.set(expanded)}
        onSelectFeed={() => {
          selection.set({ type: "feed" });
          selectedName.set("feed");
        }}
        onSelectTasks={() => {
          selection.set({ type: "tasks" });
          selectedName.set("tasks");
        }}
        onSelectMessages={() => {
          selection.set({ type: "messages" });
          selectedName.set("messages");
        }}
        onSelect={selectAgent}
      />
      <View class="flex-1 p-4 gap-2">
        <Text testID={`agent-nav-selected-${selectedName()}`}>
          {selectedName()}
        </Text>
      </View>
      <QuickSwitcher
        open={switcherOpen()}
        agents={ordered}
        tasks={SAMPLE_TASKS}
        onOpenChange={(open) => switcherOpen.set(open)}
        onSelectScreen={(id) => {
          selection.set({ type: id });
          selectedName.set(id);
        }}
        onSelectAgent={selectAgent}
        onSelectTask={() => {
          selection.set({ type: "tasks" });
          selectedName.set("tasks");
        }}
      />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));

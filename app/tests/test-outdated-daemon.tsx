import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import {
  AgentsSidebar,
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  sortAgents,
  type WorkspaceSelection,
} from "../src/features/workspace";
import {
  OutdatedDaemonBanner,
  OutdatedDaemonConfirmSheet,
  createOutdatedDaemonController,
} from "../src/shell/outdated-daemon";

/**
 * Outdated-daemon banner over workspace chrome (no live daemon).
 */
function Harness() {
  const controller = createOutdatedDaemonController({
    reconnect: async () => {},
    getClient: () => null,
  });
  controller.applyEnsureResult({ kind: "outdated_busy" });
  const ordered = sortAgents(SAMPLE_AGENTS);
  const selection = signal<WorkspaceSelection>({ type: "feed" });
  const agentsExpanded = signal(true);
  return (
    <View testID="outdated-daemon-harness" class="flex-1 bg-background">
      <OutdatedDaemonBanner controller={controller} />
      <View class="flex-1 flex-row">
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
      <OutdatedDaemonConfirmSheet controller={controller} />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));

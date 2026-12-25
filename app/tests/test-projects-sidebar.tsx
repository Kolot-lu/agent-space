import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { SAMPLE_PROJECTS } from "../src/features/projects";
import { AgentsSidebar, type WorkspaceSelection } from "../src/features/workspace";

/** Sidebar project row with icon for screenshot / chrome tests. */
function Harness() {
  const selection = signal<WorkspaceSelection>({ type: "feed" });
  return (
    <View testID="sidebar-shot-root" class="flex-1 flex-row bg-background">
      <AgentsSidebar
        project={SAMPLE_PROJECTS[0]!}
        agents={[]}
        selection={selection()}
        onNavigate={(target) => selection.set({ type: target })}
        onSelectProjects={() => undefined}
      />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));

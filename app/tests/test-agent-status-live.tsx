import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { Agent, AgentStatus } from "../src/generated";
import {
  AgentsSidebar,
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  sortAgents,
} from "../src/features/workspace";
import { QuickSwitcher } from "../src/features/switcher";
import { Button } from "../src/ui";

/** Sidebar and quick switcher over agents whose status changes while they are on screen. */
function Harness() {
  const agents = signal<readonly Agent[]>(sortAgents(SAMPLE_AGENTS));
  const switcherOpen = signal(false);

  function set(status: AgentStatus): void {
    agents.set(
      agents().map((agent) => (agent.name === "backend" ? { ...agent, status } : agent)),
    );
  }

  return (
    <View testID="status-live-root" class="flex-1 flex-row">
      <AgentsSidebar
        project={SAMPLE_WORKSPACE_PROJECT}
        agents={agents()}
        selection={{ type: "feed" }}
        agentsExpanded
        onAgentsExpandedChange={() => undefined}
        onNavigate={() => undefined}
        onSelect={() => undefined}
      />
      <View class="flex-1 p-4 gap-2">
        <Button testID="status-live-pause" label="Pause" onPress={() => set({ type: "paused" })} />
        {/* The agent fails a second after the switcher opens, long after the test looked at it. */}
        <Button
          testID="status-live-switcher-then-fail"
          label="Switcher, then fail"
          onPress={() => {
            switcherOpen.set(true);
            setTimeout(() => set({ type: "failed", reason: "no answer" }), 1000);
          }}
        />
      </View>
      <QuickSwitcher
        open={switcherOpen()}
        agents={agents()}
        tasks={[]}
        onOpenChange={(open) => switcherOpen.set(open)}
        onSelectScreen={() => undefined}
        onSelectAgent={() => undefined}
        onSelectTask={() => undefined}
      />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));

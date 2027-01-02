import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import type { Agent } from "../../generated";
import { AgentDetailsCard } from "./agent-details-card";

/** Shows the agent's details card alone in the main window. */
export function mountAgentCard(agent: Agent): void {
  mount(() => (
    <Window id="main">
      <View class="flex-1 bg-card p-4">
        <AgentDetailsCard agent={agent} providerLabel="Cursor" modelLabel="gpt-5" />
      </View>
    </Window>
  ));
}

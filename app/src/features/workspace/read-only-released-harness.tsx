import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import type { Agent } from "../../generated";
import { AgentDetailsCard } from "./agent-details-card";
import { SAMPLE_AGENTS } from "./sample-agents";

/** A read-only agent that gave back every snapshot it had. */
const AGENT: Agent = {
  ...SAMPLE_AGENTS[0]!,
  workspace: {
    kind: "read_only",
    cwd: "/Users/me/code/shop-api/worktrees/reviewer/backend.ro",
    read_only: [],
  },
};

mount(() => (
  <Window id="main">
    <View class="flex-1 bg-card p-4">
      <AgentDetailsCard agent={AGENT} providerLabel="Cursor" modelLabel="gpt-5" />
    </View>
  </Window>
));

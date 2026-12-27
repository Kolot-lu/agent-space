import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import type { Agent } from "../../generated";
import { AgentDetailsCard } from "./agent-details-card";
import { SAMPLE_AGENTS } from "./sample-agents";

const SNAPSHOT = "/Users/me/code/shop-api/worktrees/reviewer/backend.ro";

/** An agent whose role reads a repo and writes none: it works in a read-only copy. */
const AGENT: Agent = {
  ...SAMPLE_AGENTS[0]!,
  workspace: {
    kind: "read_only",
    cwd: SNAPSHOT,
    read_only: [{ repo: "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee", path: SNAPSHOT }],
  },
};

mount(() => (
  <Window id="main">
    <View class="flex-1 bg-card p-4">
      <AgentDetailsCard agent={AGENT} providerLabel="Cursor" modelLabel="gpt-5" />
    </View>
  </Window>
));

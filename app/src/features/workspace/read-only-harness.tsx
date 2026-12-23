import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import type { Agent } from "../../generated";
import { AgentDetailsCard } from "./agent-details-card";
import { SAMPLE_AGENTS } from "./sample-agents";

const HOME = "/Users/me/code/shop-api";

/** An agent working in a worktree with one writable and two read-only snapshots. */
const AGENT: Agent = {
  ...SAMPLE_AGENTS[0]!,
  workspace: {
    kind: "worktree",
    cwd: `${HOME}/worktrees/frontend/frontend`,
    repo: "ffffffff-ffff-4fff-8fff-ffffffffffff",
    others: [],
    read_only: [
      { repo: "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee", path: `${HOME}/worktrees/frontend/backend.ro` },
      { repo: "dddddddd-dddd-4ddd-8ddd-dddddddddddd", path: `${HOME}/worktrees/frontend/infra.ro` },
    ],
  },
};

mount(() => (
  <Window id="main">
    <View class="flex-1 bg-card p-4">
      <AgentDetailsCard agent={AGENT} providerLabel="Cursor" modelLabel="gpt-5" />
    </View>
  </Window>
));

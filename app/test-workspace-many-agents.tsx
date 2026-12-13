import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import type { Agent } from "./src/generated";
import {
  AgentsSidebar,
  SAMPLE_WORKSPACE_PROJECT,
} from "./src/features/workspace";

const EMPTY_USAGE = {
  input: 0,
  output: 0,
  cache_read: 0,
  cache_write: 0,
} as const;

/** 30 agents to verify the sidebar Scroll reaches the last row. */
const MANY_AGENTS: Agent[] = Array.from({ length: 30 }, (_, i) => {
  const n = String(i + 1).padStart(2, "0");
  return {
    id: `00000000-0000-4000-8000-0000000000${n}`,
    project_id: SAMPLE_WORKSPACE_PROJECT.id,
    name: i === 0 ? "coordinator" : `worker-${n}`,
    role: i === 0 ? "coordinator" : `worker-${n}`,
    kind: i === 0 ? "coordinator" : "worker",
    model: { provider: "claude", model: "sonnet" },
    permission_mode: "manual",
    status: { type: "idle" },
    token_usage: { ...EMPTY_USAGE },
  } satisfies Agent;
});

mount(() => (
  <Window id="main">
    <View class="flex-1 flex-row" style={{ height: 320 }}>
      <AgentsSidebar
        projectName={SAMPLE_WORKSPACE_PROJECT.name}
        agents={MANY_AGENTS}
        selectedId={MANY_AGENTS[0]!.id}
      />
    </View>
  </Window>
));

import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { Agent, AgentId, AgentStatus } from "../src/generated";
import {
  AgentsSidebar,
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
} from "../src/features/workspace";
import type { AgentFacts } from "../src/features/workspace/agent-status";
import type { SessionsStore } from "../src/features/sessions";
import { Button } from "../src/ui";

type Row = readonly [name: string, status: AgentStatus, facts?: AgentFacts];

const ROWS: readonly Row[] = [
  ["working", { type: "running" }],
  ["starting", { type: "starting" }],
  ["command", { type: "idle" }, { command: { position: 2 } }],
  ["permission", { type: "waiting_permission" }],
  ["question", { type: "idle" }, { question: true }],
  ["limit", { type: "waiting_limit", provider: "claude", resets_at: Date.UTC(2026, 0, 1, 15) }],
  ["ready", { type: "idle" }],
  ["asleep", { type: "asleep" }],
  ["paused", { type: "paused" }],
  ["queued", { type: "created" }],
  ["stopped", { type: "stopped" }],
  ["failed", { type: "failed", reason: "the provider did not answer" }],
];

const BASE = SAMPLE_AGENTS.find((agent) => agent.name === "backend")!;

const AGENTS: readonly Agent[] = ROWS.map(([name, status]) => ({
  ...BASE,
  id: `agent-${name}`,
  name,
  status,
}));

/** A sidebar with one agent in every state. */
function Harness() {
  const asked = signal(false);
  const factsFor = (agent: AgentId): AgentFacts => {
    const facts = ROWS.find(([name]) => `agent-${name}` === agent)?.[2] ?? {};
    return agent === "agent-ready" && asked() ? { ...facts, permission: true } : facts;
  };
  const sessions = {
    queuePosition: (agent: AgentId) => (agent === "agent-queued" ? 1 : null),
    slots: () => null,
  } as unknown as SessionsStore;
  return (
    <View testID="agent-states" class="flex-1 flex-row bg-background">
      <AgentsSidebar
        project={SAMPLE_WORKSPACE_PROJECT}
        agents={AGENTS}
        selection={{ type: "feed" }}
        agentsExpanded
        onAgentsExpandedChange={() => undefined}
        onNavigate={() => undefined}
        onSelect={() => undefined}
        factsFor={factsFor}
        sessionsStore={sessions}
      />
      <View class="p-4">
        <Button testID="agent-states-ask" label="Ask permission" onPress={() => asked.set(true)} />
      </View>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));

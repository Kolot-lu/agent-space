import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";
import type { Agent, AgentStatus, Command, LimitState, SessionSlots } from "../src/generated";
import { createSessionsStore } from "../src/features/sessions";
import { SAMPLE_PROVIDERS } from "../src/features/settings/sample-models";
import {
  AgentDetail,
  AgentsSidebar,
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  sortAgents,
  type WorkspaceSelection,
} from "../src/features/workspace";
import { bindSessionsFakeDaemon, sampleSessionTimeline } from "./sessions-fake-daemon";

const FRONTEND = SAMPLE_AGENTS[0]!.id;
const BACKEND = SAMPLE_AGENTS[2]!.id;
const TESTS = SAMPLE_AGENTS[3]!.id;
const RESET = Date.UTC(2026, 5, 18, 15, 0);
const NOW_MS = Date.UTC(2026, 5, 18, 14, 22);

export type SessionsHarnessView = "asleep" | "queued" | "kept-awake" | "limit-asleep";

const SELECTED: Record<SessionsHarnessView, string> = {
  asleep: BACKEND,
  queued: FRONTEND,
  "kept-awake": TESTS,
  "limit-asleep": BACKEND,
};

function withStatus(index: number, status: AgentStatus): Agent {
  return { ...SAMPLE_AGENTS[index]!, status };
}

function agentsFor(view: SessionsHarnessView): Agent[] {
  const backend: AgentStatus =
    view === "limit-asleep"
      ? { type: "waiting_limit", provider: "claude", resets_at: RESET }
      : { type: "asleep" };
  return sortAgents([
    withStatus(0, { type: "created" }),
    withStatus(1, { type: "running" }),
    withStatus(2, backend),
    withStatus(3, { type: "idle" }),
  ]);
}

/** Every slot taken, one agent queued, two asleep; `tests` kept awake by a dev server. */
export const SAMPLE_SLOTS: SessionSlots = {
  live: 4,
  cap: 4,
  queued: [
    {
      agent: FRONTEND,
      project: SAMPLE_WORKSPACE_PROJECT.id,
      kind: "spawn",
      since: NOW_MS - 60_000,
      has_prompt: true,
    },
  ],
  asleep: 2,
  asleep_with_limit: [],
  kept_awake: [TESTS],
};

function slotsFor(view: SessionsHarnessView): SessionSlots {
  return view === "limit-asleep" ? { ...SAMPLE_SLOTS, asleep_with_limit: [BACKEND] } : SAMPLE_SLOTS;
}

const LIMIT: LimitState = {
  provider: "claude",
  provider_name: "Claude",
  kind: "window_5h",
  resets_at: RESET,
  next_check_at: RESET + 30_000,
  agents: [BACKEND],
};

/**
 * Agents sidebar + agent detail with asleep, queued, kept-awake and limit-asleep agents.
 */
export function SessionsHarness(props: { readonly view: SessionsHarnessView }) {
  const agents = signal(agentsFor(props.view));
  const selection = signal<WorkspaceSelection>({ type: "agent", id: SELECTED[props.view] });
  const ready = signal(false);
  const commands = signal<string[]>([]);
  const socket = new FakeWebSocket({ autoOpen: true });
  const client = createDaemonClient({
    token: "test-token",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });
  bindSessionsFakeDaemon({
    socket,
    agents: agents(),
    events: sampleSessionTimeline(BACKEND),
    onCommand: (command: Command) => commands.set([...commands(), command.type]),
    onReady: () => ready.set(true),
  });
  client.start();
  const sessions = createSessionsStore();
  sessions.seed(slotsFor(props.view), client);
  const limits = props.view === "limit-asleep" ? [LIMIT] : [];

  const selected = (): Agent | null => {
    const sel = selection();
    return sel.type === "agent" ? (agents().find((a) => a.id === sel.id) ?? null) : null;
  };

  return (
    <View testID="sessions-root" class="flex-1 bg-background">
      <If when={ready()}>
        <View class="flex-1 flex-row min-h-0">
          <AgentsSidebar
            project={SAMPLE_WORKSPACE_PROJECT}
            agents={agents()}
            selection={selection()}
            providers={SAMPLE_PROVIDERS}
            sessionsStore={sessions}
            onNavigate={(target) => selection.set({ type: target })}
            onSelect={(agent) => selection.set({ type: "agent", id: agent.id })}
          />
          <AgentDetail
            agent={selected()}
            agents={agents()}
            client={client}
            sessions={sessions}
            limits={limits}
            nowMs={NOW_MS}
            providers={SAMPLE_PROVIDERS}
            onSession={async (agent, command) => {
              const updated = await sessions.run(command, agent.id);
              agents.set(agents().map((a) => (a.id === updated.id ? updated : a)));
            }}
          />
        </View>
      </If>
      <Text testID="sessions-commands" class="h-px opacity-0">
        {`commands:${commands().join(",")}`}
      </Text>
    </View>
  );
}

export function mountSessionsView(view: SessionsHarnessView): void {
  mount(() => (
    <Window id="main" title={`sessions-${view}`}>
      <SessionsHarness view={view} />
    </Window>
  ));
}

import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import type {
  Agent,
  ClientMessage,
  Event,
  ServerMessage,
  TokenUsage,
} from "../src/generated";
import {
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  WorkspaceScreen,
} from "../src/features/workspace";
import { Button } from "../src/ui";

const EMPTY_USAGE: TokenUsage = {
  input: 0,
  output: 0,
  cache_read: 0,
  cache_write: 0,
};

/** Lifetime usage that formats as the design chip `1.2M`. */
export const FRONTEND_USAGE: TokenUsage = {
  input: 384_000,
  output: 52_000,
  cache_read: 724_000,
  cache_write: 40_000,
};

const SEEDED_USAGE: Record<string, TokenUsage> = {
  frontend: FRONTEND_USAGE,
  coordinator: {
    input: 300_000,
    output: 40_000,
    cache_read: 50_000,
    cache_write: 10_000,
  },
  backend: {
    input: 200_000,
    output: 30_000,
    cache_read: 60_000,
    cache_write: 10_000,
  },
  tests: {
    input: 150_000,
    output: 20_000,
    cache_read: 25_000,
    cache_write: 5_000,
  },
};

export type TokenUsageHarnessProps = {
  readonly seedUsage: boolean;
  readonly showControls: boolean;
};

/**
 * Workspace with a fake daemon, seeded agents, and live `agent_saved` usage updates.
 */
export function TokenUsageHarness(props: TokenUsageHarnessProps) {
  const socket = new FakeWebSocket({ autoOpen: true });
  const agents = signal<Agent[]>(
    SAMPLE_AGENTS.map((agent) => ({
      ...agent,
      token_usage: props.seedUsage
        ? { ...(SEEDED_USAGE[agent.name] ?? EMPTY_USAGE) }
        : { ...EMPTY_USAGE },
    })),
  );
  const ready = signal(false);

  const client = createDaemonClient({
    token: "test-token",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });

  const originalSend = socket.send.bind(socket);
  socket.send = (data: string) => {
    originalSend(data);
    void handleClientMessage(data);
  };

  async function handleClientMessage(raw: string): Promise<void> {
    let message: ClientMessage;
    try {
      message = JSON.parse(raw) as ClientMessage;
    } catch {
      return;
    }
    if (message.type === "hello") {
      reply({
        type: "welcome",
        protocol_version: PROTOCOL_VERSION,
        daemon_version: "0.0.0-test",
      });
      queueMicrotask(() => ready.set(true));
      return;
    }
    if (message.type !== "request") {
      return;
    }
    const { id, command } = message;
    if (command.type === "list_agents") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "agents", agents: agents() },
        },
      });
      return;
    }
    if (command.type === "tail_events") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "agent_events", events: [] },
        },
      });
      return;
    }
    if (command.type === "list_messages") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "messages", messages: [] },
        },
      });
      return;
    }
    if (command.type === "list_pending_permissions") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "permissions", requests: [] },
        },
      });
    }
  }

  function reply(message: ServerMessage): void {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
  }

  function pushEvent(event: Event): void {
    reply({ type: "event", event });
  }

  function replaceAgent(updated: Agent): void {
    agents.set(agents().map((agent) => (agent.id === updated.id ? updated : agent)));
    pushEvent({ type: "agent_saved", agent: updated });
  }

  function loadUsage(): void {
    const next = agents().map((agent) => ({
      ...agent,
      token_usage: { ...(SEEDED_USAGE[agent.name] ?? EMPTY_USAGE) },
    }));
    agents.set(next);
    for (const agent of next) {
      pushEvent({ type: "agent_saved", agent });
    }
  }

  function bumpFrontendUsage(): void {
    const current = agents().find((agent) => agent.name === "frontend");
    if (current == null) {
      return;
    }
    replaceAgent({
      ...current,
      token_usage: {
        ...current.token_usage,
        cache_read: current.token_usage.cache_read + 300_000,
      },
    });
  }

  client.start();

  return (
    <View class="flex-1">
      <If when={props.showControls}>
        <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border flex-none">
          <Button
            label="Load usage"
            size="sm"
            testID="token-usage-load"
            onPress={loadUsage}
          />
          <Button
            label="Bump frontend usage"
            size="sm"
            testID="token-usage-bump"
            onPress={bumpFrontendUsage}
          />
        </View>
      </If>
      <If when={ready()}>
        <View class="flex-1 min-h-0">
          <WorkspaceScreen
            project={SAMPLE_WORKSPACE_PROJECT}
            client={client}
            onBack={() => undefined}
          />
        </View>
      </If>
    </View>
  );
}

export function mountTokenUsageHarness(props: TokenUsageHarnessProps): void {
  mount(() => (
    <Window id="main">
      <TokenUsageHarness
        seedUsage={props.seedUsage}
        showControls={props.showControls}
      />
    </Window>
  ));
}

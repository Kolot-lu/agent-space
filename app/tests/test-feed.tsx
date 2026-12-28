import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import type {
  Agent,
  AgentEvent,
  ClientMessage,
  Event,
  ServerMessage,
} from "../src/generated";
import {
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  WorkspaceScreen,
} from "../src/features/workspace";
import { Button } from "../src/ui";

const COORD = SAMPLE_AGENTS.find((a) => a.kind === "coordinator")!;

/**
 * Feed harness: starts with zero agents; can load coordinator + stream.
 */
function Harness() {
  const socket = new FakeWebSocket({ autoOpen: true });
  const agents = signal<Agent[]>([]);
  const lastCoord = signal("");
  const ready = signal(false);
  const history = signal<AgentEvent[]>([
    {
      agent_id: COORD.id,
      seq: 1,
      at: 1,
      kind: { type: "assistant_text", text: "coord-stream-hello" },
    },
  ]);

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
    if (command.type === "list_feed" || command.type === "list_reports") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output:
            command.type === "list_feed"
              ? { type: "feed", entries: [] }
              : { type: "reports", reports: [] },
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
      return;
    }
    if (command.type === "tail_events") {
      const events = history()
        .filter((e) => e.agent_id === command.agent && e.seq > command.after_seq)
        .slice(0, command.limit);
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "agent_events", events },
        },
      });
      return;
    }
    if (command.type === "send_to_coordinator") {
      lastCoord.set(`${command.project}|${command.text}`);
      reply({
        type: "response",
        id,
        outcome: { status: "success", output: { type: "prompt_delivery", delivery: { type: "sent" } } },
      });
      if (agents().length === 0) {
        agents.set([COORD]);
        pushEvent({ type: "agent_saved", agent: COORD });
      }
    }
  }

  function reply(message: ServerMessage): void {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
  }

  function pushEvent(event: Event): void {
    reply({ type: "event", event });
  }

  function showCoordinator(): void {
    agents.set([...SAMPLE_AGENTS]);
    for (const agent of SAMPLE_AGENTS) {
      pushEvent({ type: "agent_saved", agent });
    }
  }

  client.start();

  return (
    <View class="flex-1">
      <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border flex-none">
        <Button
          label="Load coordinator"
          size="sm"
          testID="feed-harness-load-coord"
          onPress={showCoordinator}
        />
        <Text testID="feed-last-coord" class="text-[12px] text-muted-foreground">
          {lastCoord() || "(no send)"}
        </Text>
      </View>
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

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));

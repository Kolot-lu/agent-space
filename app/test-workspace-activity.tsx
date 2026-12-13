import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "./src/api";
import { PROTOCOL_VERSION } from "./src/api/constants";
import { FakeWebSocket } from "./src/api/fake-socket";
import type {
  AgentEvent,
  ClientMessage,
  Event,
  Message,
  ServerMessage,
} from "./src/generated";
import {
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  WorkspaceScreen,
} from "./src/features/workspace";
import { Button } from "./src/ui";

const COORD = SAMPLE_AGENTS.find((a) => a.kind === "coordinator")!;

/**
 * Activity stream harness: delayed history + early live events + unread messages.
 */
function Harness() {
  const socket = new FakeWebSocket({ autoOpen: true });
  const ready = signal(false);
  const historyDelayMs = signal(40);
  const pendingLive = signal<AgentEvent[]>([]);
  const history = signal<AgentEvent[]>([
    {
      agent_id: COORD.id,
      seq: 1,
      at: 1,
      kind: { type: "started" },
    },
    {
      agent_id: COORD.id,
      seq: 2,
      at: 2,
      kind: { type: "assistant_text", text: "history-two" },
    },
  ]);
  const mailbox = signal<Message[]>([
    {
      id: "m1",
      project_id: SAMPLE_WORKSPACE_PROJECT.id,
      from: { type: "user" },
      to: { type: "agent", id: COORD.id },
      kind: "note",
      subject: "hi",
      body: "please look",
      created_at: 1,
    },
    {
      id: "m2",
      project_id: SAMPLE_WORKSPACE_PROJECT.id,
      from: { type: "user" },
      to: { type: "agent", id: COORD.id },
      kind: "note",
      subject: "hi2",
      body: "also this",
      created_at: 2,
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
          output: { type: "agents", agents: [...SAMPLE_AGENTS] },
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
          output: { type: "messages", messages: mailbox() },
        },
      });
      return;
    }
    if (command.type === "list_pending_permissions") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "failure",
          error: {
            code: "provider_unavailable",
            message: "ListPendingPermissions is not wired yet",
          },
        },
      });
      return;
    }
    if (command.type === "tail_events") {
      const delay = historyDelayMs();
      const events = history()
        .filter((e) => e.agent_id === command.agent && e.seq > command.after_seq)
        .slice(0, command.limit);
      setTimeout(() => {
        reply({
          type: "response",
          id,
          outcome: {
            status: "success",
            output: { type: "agent_events", events },
          },
        });
      }, delay);
      return;
    }
    if (
      command.type === "send_input" ||
      command.type === "pause_agent" ||
      command.type === "resume_agent" ||
      command.type === "stop_agent"
    ) {
      reply({
        type: "response",
        id,
        outcome: { status: "success", output: { type: "done" } },
      });
    }
  }

  function reply(message: ServerMessage): void {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
  }

  function pushEvent(event: Event): void {
    reply({ type: "event", event });
  }

  function pushLiveBeforeHistory(): void {
    const early: AgentEvent = {
      agent_id: COORD.id,
      seq: 3,
      at: 3,
      kind: { type: "assistant_text", text: "live-before-history" },
    };
    pendingLive.set([...pendingLive(), early]);
    pushEvent({ type: "agent_event_appended", event: early });
  }

  function pushLiveAfter(): void {
    const next: AgentEvent = {
      agent_id: COORD.id,
      seq: 4,
      at: 4,
      kind: {
        type: "tool_call",
        call_id: "t1",
        title: "Read src",
        tool_kind: "read",
      },
    };
    pushEvent({ type: "agent_event_appended", event: next });
    const result: AgentEvent = {
      agent_id: COORD.id,
      seq: 5,
      at: 5,
      kind: {
        type: "tool_result",
        call_id: "t1",
        status: "completed",
        output: "file ok",
      },
    };
    pushEvent({ type: "agent_event_appended", event: result });
  }

  function pushDuplicate(): void {
    const dup: AgentEvent = {
      agent_id: COORD.id,
      seq: 2,
      at: 2,
      kind: { type: "assistant_text", text: "history-two" },
    };
    pushEvent({ type: "agent_event_appended", event: dup });
  }

  client.start();

  return (
    <View class="flex-1">
      <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border flex-none flex-wrap">
        <Button
          label="Live early"
          size="sm"
          testID="activity-push-early"
          onPress={pushLiveBeforeHistory}
        />
        <Button
          label="Live after"
          size="sm"
          testID="activity-push-after"
          onPress={pushLiveAfter}
        />
        <Button
          label="Dup seq2"
          size="sm"
          testID="activity-push-dup"
          onPress={pushDuplicate}
        />
        <Text testID="activity-harness-ready" class="text-[11px] text-muted-foreground">
          {ready() ? "ready" : "…"}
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

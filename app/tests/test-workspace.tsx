import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import type {
  Agent,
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

/**
 * Headless workspace harness: FakeWebSocket daemon + live event / send logging.
 */
function Harness() {
  const socket = new FakeWebSocket({ autoOpen: true });
  const agents = signal<Agent[]>([...SAMPLE_AGENTS]);
  const lastSend = signal("");
  const lastCoordinator = signal("");
  const lastAnswer = signal("");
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
      return;
    }
    if (command.type === "send_to_coordinator") {
      lastCoordinator.set(`${command.project}|${command.text}`);
      reply({
        type: "response",
        id,
        outcome: { status: "success", output: { type: "prompt_delivery", delivery: { type: "sent" } } },
      });
      return;
    }
    if (command.type === "set_permission_mode") {
      const current = agents().find((a) => a.id === command.agent);
      if (current == null) {
        reply({
          type: "response",
          id,
          outcome: {
            status: "failure",
            error: { code: "not_found", message: "agent missing" },
          },
        });
        return;
      }
      const updated: Agent = { ...current, permission_mode: command.mode };
      agents.set(agents().map((a) => (a.id === updated.id ? updated : a)));
      reply({
        type: "response",
        id,
        outcome: { status: "success", output: { type: "agent", agent: updated } },
      });
      pushEvent({ type: "agent_saved", agent: updated });
      return;
    }
    if (command.type === "answer_permission") {
      lastAnswer.set(`${command.request}|${command.option_id}`);
      reply({
        type: "response",
        id,
        outcome: { status: "success", output: { type: "done" } },
      });
      return;
    }
    if (command.type === "send_input") {
      lastSend.set(`${command.agent}|${command.text}`);
      reply({
        type: "response",
        id,
        outcome: { status: "success", output: { type: "prompt_delivery", delivery: { type: "sent" } } },
      });
      return;
    }
    if (
      command.type === "pause_agent" ||
      command.type === "resume_agent" ||
      command.type === "stop_agent"
    ) {
      const current = agents().find((a) => a.id === command.agent);
      if (current == null) {
        reply({
          type: "response",
          id,
          outcome: {
            status: "failure",
            error: { code: "not_found", message: "agent missing" },
          },
        });
        return;
      }
      const nextStatus =
        command.type === "pause_agent"
          ? ({ type: "paused" } as const)
          : command.type === "resume_agent"
            ? ({ type: "running" } as const)
            : ({ type: "stopped" } as const);
      const updated: Agent = { ...current, status: nextStatus };
      agents.set(agents().map((a) => (a.id === updated.id ? updated : a)));
      reply({
        type: "response",
        id,
        outcome: { status: "success", output: { type: "agent", agent: updated } },
      });
      pushEvent({ type: "agent_saved", agent: updated });
    }
  }

  function reply(message: ServerMessage): void {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
  }

  function pushEvent(event: Event): void {
    reply({ type: "event", event });
  }

  function simulateFrontendRunning(): void {
    const current = agents().find((a) => a.name === "frontend");
    if (current == null) {
      return;
    }
    const updated: Agent = { ...current, status: { type: "running" } };
    agents.set(agents().map((a) => (a.id === updated.id ? updated : a)));
    pushEvent({ type: "agent_saved", agent: updated });
  }

  client.start();

  return (
    <View class="flex-1">
      <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border flex-none flex-wrap">
        <Button
          label="Push frontend running"
          size="sm"
          testID="workspace-sim-running"
          onPress={simulateFrontendRunning}
        />
        <Text testID="workspace-last-send" class="text-[12px] text-muted-foreground">
          {lastSend() || "(no send)"}
        </Text>
        <Text testID="workspace-last-coord" class="text-[12px] text-muted-foreground">
          {lastCoordinator() || "(no coord)"}
        </Text>
        <Text testID="workspace-last-answer" class="text-[12px] text-muted-foreground">
          {lastAnswer() || "(no answer)"}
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

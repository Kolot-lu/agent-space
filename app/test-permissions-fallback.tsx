import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "./src/api";
import { PROTOCOL_VERSION } from "./src/api/constants";
import { FakeWebSocket } from "./src/api/fake-socket";
import type {
  ClientMessage,
  PermissionRequest,
  ServerMessage,
} from "./src/generated";
import {
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  WorkspaceScreen,
} from "./src/features/workspace";
import { Button } from "./src/ui";

const FRONTEND = SAMPLE_AGENTS.find((a) => a.name === "frontend")!;

/**
 * ListPendingPermissions not implemented — live permission_saved only.
 */
function Harness() {
  const socket = new FakeWebSocket({ autoOpen: true });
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
          output: { type: "agents", agents: [...SAMPLE_AGENTS] },
        },
      });
      return;
    }
    if (
      command.type === "list_messages" ||
      command.type === "tail_events" ||
      command.type === "list_pending_permissions"
    ) {
      reply({
        type: "response",
        id,
        outcome: {
          status: "failure",
          error: {
            code: "provider_unavailable",
            message: `${command.type} is not wired yet`,
          },
        },
      });
      return;
    }
    if (
      command.type === "answer_permission" ||
      command.type === "send_to_coordinator" ||
      command.type === "send_input"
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

  function pushLive(): void {
    const request: PermissionRequest = {
      id: "live-only-1",
      agent_id: FRONTEND.id,
      tool_title: "git push",
      description: "Publish branch",
      options: [
        { id: "opt-once", label: "Allow once", kind: "allow_once" },
        { id: "opt-deny", label: "Deny", kind: "reject_once" },
      ],
      status: { type: "pending" },
      created_at: 10,
    };
    reply({ type: "event", event: { type: "permission_saved", request } });
  }

  client.start();

  return (
    <View class="flex-1">
      <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border flex-none">
        <Button
          label="Live only"
          size="sm"
          testID="perm-fallback-push"
          onPress={pushLive}
        />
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

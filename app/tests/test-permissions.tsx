import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import type {
  ClientMessage,
  Event,
  PermissionRequest,
  ServerMessage,
} from "../src/generated";
import {
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  WorkspaceScreen,
} from "../src/features/workspace";
import { Button } from "../src/ui";

const FRONTEND = SAMPLE_AGENTS.find((a) => a.name === "frontend")!;

const OPTIONS = [
  { id: "opt-once", label: "Allow once", kind: "allow_once" as const },
  { id: "opt-always", label: "Always allow", kind: "allow_always" as const },
  { id: "opt-deny", label: "Deny", kind: "reject_once" as const },
];

function makeRequest(
  id: string,
  createdAt: number,
  tool = "rm -rf dist",
): PermissionRequest {
  return {
    id,
    agent_id: FRONTEND.id,
    tool_title: tool,
    description: "Clean build output",
    options: OPTIONS,
    status: { type: "pending" },
    created_at: createdAt,
  };
}

/**
 * Permissions harness: ListPendingPermissions + live permission_saved / answer.
 */
function Harness() {
  const socket = new FakeWebSocket({ autoOpen: true });
  const listed = signal<PermissionRequest[]>([
    makeRequest("perm-1", 1, "rm -rf dist"),
    makeRequest("perm-2", 2, "pnpm test"),
  ]);
  const lastAnswer = signal("");
  const ready = signal(false);
  let openNeedsYou: (() => void) | null = null;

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
          output: { type: "messages", messages: [] },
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
    if (command.type === "list_pending_permissions") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "permissions", requests: listed() },
        },
      });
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
    if (command.type === "send_to_coordinator" || command.type === "send_input") {
      reply({
        type: "response",
        id,
        outcome: { status: "success", output: { type: "prompt_delivery", delivery: { type: "sent" } } },
      });
    }
  }

  function reply(message: ServerMessage): void {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
  }

  function pushEvent(event: Event): void {
    reply({ type: "event", event });
  }

  function pushLivePermission(): void {
    const request = makeRequest("perm-live", 3, "curl example.com");
    listed.set([...listed(), request]);
    pushEvent({ type: "permission_saved", request });
  }

  function pushAnswered(): void {
    const answered: PermissionRequest = {
      ...makeRequest("perm-1", 1),
      status: { type: "answered", option_id: "opt-once", by: "user" },
    };
    listed.set(listed().filter((r) => r.id !== "perm-1"));
    pushEvent({ type: "permission_saved", request: answered });
  }

  function pushDuplicateListed(): void {
    pushEvent({
      type: "permission_saved",
      request: makeRequest("perm-1", 1, "rm -rf dist"),
    });
  }

  client.start();

  return (
    <View class="flex-1">
      <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border flex-none flex-wrap">
        <Button
          label="Live perm"
          size="sm"
          testID="perm-push-live"
          onPress={pushLivePermission}
        />
        <Button
          label="Answered perm-1"
          size="sm"
          testID="perm-push-answered"
          onPress={pushAnswered}
        />
        <Button
          label="Top bar count"
          size="sm"
          testID="perm-top-bar"
          onPress={() => openNeedsYou?.()}
        />
        <Button
          label="Dup perm-1"
          size="sm"
          testID="perm-push-dup"
          onPress={pushDuplicateListed}
        />
        <Text testID="perm-last-answer" class="text-[12px] text-muted-foreground">
          {lastAnswer() || "(no answer)"}
        </Text>
      </View>
      <If when={ready()}>
        <View class="flex-1 min-h-0">
          <WorkspaceScreen
            project={SAMPLE_WORKSPACE_PROJECT}
            client={client}
            onBack={() => undefined}
            onBindOpenFirstPending={(handler) => {
              openNeedsYou = handler;
            }}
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

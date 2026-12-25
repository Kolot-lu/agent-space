import { Text, View, mount, signal, untracked } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import type { ClientMessage, ServerMessage } from "../src/generated";
import { reviewChangesetId } from "../src/features/changesets";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT, WorkspaceScreen } from "../src/features/workspace";
import { Button } from "../src/ui";
import { MA_PROJECT, createMessageActionsState } from "./message-actions-fake";

/**
 * Workspace with targeted messages: Approve/Reject/Open, live reload and the Rules badge.
 */
function Harness() {
  const socket = new FakeWebSocket({ autoOpen: true });
  const ready = signal(false);
  const state = createMessageActionsState();
  const client = createDaemonClient({
    token: "test-token",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });
  const originalSend = socket.send.bind(socket);
  socket.send = (data: string) => {
    originalSend(data);
    handle(data);
  };

  function reply(message: ServerMessage): void {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
  }

  function handle(raw: string): void {
    const message = JSON.parse(raw) as ClientMessage;
    if (message.type === "hello") {
      reply({ type: "welcome", protocol_version: PROTOCOL_VERSION, daemon_version: "0.0.0-test" });
      queueMicrotask(() => ready.set(true));
      return;
    }
    if (message.type !== "request") {
      return;
    }
    const { id, command } = message;
    const known = untracked(() => state.answer(command));
    const output =
      known ??
      (command.type === "list_agents"
        ? { type: "agents", agents: SAMPLE_AGENTS }
        : command.type === "list_tasks"
          ? { type: "tasks", tasks: [] }
          : command.type === "list_pending_permissions"
            ? { type: "permissions", requests: [] }
            : { type: "done" });
    reply({ type: "response", id, outcome: { status: "success", output: output as never } });
  }

  function pushRulesChanged(): void {
    state.proposed.set(state.proposed().slice(1));
    reply({ type: "event", event: { type: "rules_changed", project_id: MA_PROJECT } } as ServerMessage);
  }

  client.start();

  return (
    <View class="flex-1">
      <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border flex-none">
        <Button label="Rules changed" size="sm" testID="ma-rules-changed" onPress={pushRulesChanged} />
        <Text testID="ma-review" class="text-[12px] text-muted-foreground">
          {`review:${reviewChangesetId() ?? "none"}`}
        </Text>
        <Text testID="ma-log" class="h-px opacity-0">
          {state.log()}
        </Text>
      </View>
      <If when={ready()}>
        <View class="flex-1 min-h-0">
          <WorkspaceScreen project={SAMPLE_WORKSPACE_PROJECT} client={client} onBack={() => undefined} />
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

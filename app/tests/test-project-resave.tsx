import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import type { ClientMessage, CommandOutput, ServerMessage } from "../src/generated";
import { SAMPLE_WORKSPACE_PROJECT, WorkspaceScreen } from "../src/features/workspace";
import { Button } from "../src/ui";

/** Counts how often the workspace reads its lists while the project is saved again. */
function Harness() {
  const socket = new FakeWebSocket({ autoOpen: true });
  const project = signal(SAMPLE_WORKSPACE_PROJECT);
  const ready = signal(false);
  const feedReads = signal(0);
  const agentReads = signal(0);

  const client = createDaemonClient({
    token: "test-token",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });

  const reply = (message: ServerMessage): void => {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
  };
  const send = socket.send.bind(socket);
  socket.send = (data: string) => {
    send(data);
    const message = JSON.parse(data) as ClientMessage;
    if (message.type === "hello") {
      reply({ type: "welcome", protocol_version: PROTOCOL_VERSION, daemon_version: "0.0.0-test" });
      queueMicrotask(() => ready.set(true));
      return;
    }
    if (message.type !== "request") {
      return;
    }
    const answers: Partial<Record<string, CommandOutput>> = {
      list_agents: { type: "agents", agents: [] },
      list_messages: { type: "messages", messages: [] },
      list_pending_permissions: { type: "permissions", requests: [] },
      list_feed: { type: "feed", entries: [] },
      list_reports: { type: "reports", reports: [] },
    };
    if (message.command.type === "list_feed") {
      feedReads.set(feedReads() + 1);
    }
    if (message.command.type === "list_agents") {
      agentReads.set(agentReads() + 1);
    }
    const output = answers[message.command.type] ?? { type: "done" };
    reply({ type: "response", id: message.id, outcome: { status: "success", output } });
  };

  client.start();

  return (
    <View class="flex-1">
      <View class="flex-row items-center gap-2 px-2 py-1 flex-none">
        <Button
          label="Save project"
          size="sm"
          testID="harness-resave"
          onPress={() => project.set({ ...project(), name: `${project().name}!` })}
        />
        <Text testID="harness-reads">{`reads feed=${feedReads()} agents=${agentReads()}`}</Text>
        <Text>{`name ${project().name}`}</Text>
      </View>
      <If when={ready()}>
        <View class="flex-1 min-h-0">
          <WorkspaceScreen project={project()} client={client} onBack={() => undefined} />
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

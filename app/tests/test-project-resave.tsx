import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient, type DaemonClient } from "../src/api";
import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import type { ClientMessage, CommandOutput, ServerMessage } from "../src/generated";
import {
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  WorkspaceScreen,
} from "../src/features/workspace";
import { Button } from "../src/ui";

const COORD = SAMPLE_AGENTS.find((a) => a.kind === "coordinator")!;
const WORKER = SAMPLE_AGENTS.find((a) => a.kind !== "coordinator")!;

/**
 * Counts what the workspace reads while the project or its agents are saved again, or the
 * client is replaced. `list_models` always fails, so a repeated request shows.
 */
function Harness() {
  const project = signal(SAMPLE_WORKSPACE_PROJECT);
  const ready = signal(false);
  const reads = signal<Readonly<Record<string, number>>>({});
  const count = (command: string): number => reads()[command] ?? 0;
  let saves = 0;
  let generation = 0;
  let push: (message: ServerMessage) => void = () => undefined;

  /** A client of its own fake daemon. */
  function connect(onWelcome: () => void): DaemonClient {
    generation += 1;
    const socket = new FakeWebSocket({ autoOpen: true });
    const reply = (message: ServerMessage): void => {
      queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
    };
    push = reply;
    const send = socket.send.bind(socket);
    socket.send = (data: string) => {
      send(data);
      const message = JSON.parse(data) as ClientMessage;
      if (message.type === "hello") {
        reply({ type: "welcome", protocol_version: PROTOCOL_VERSION, daemon_version: "0.0.0-test" });
        queueMicrotask(onWelcome);
        return;
      }
      if (message.type !== "request") {
        return;
      }
      const type = message.command.type;
      // Sent from inside effects, which must not write signals themselves.
      queueMicrotask(() => reads.set({ ...reads(), [type]: count(type) + 1 }));
      if (type === "list_models") {
        reply({
          type: "response",
          id: message.id,
          outcome: { status: "failure", error: { code: "internal", message: "no models" } },
        });
        return;
      }
      const answers: Partial<Record<string, CommandOutput>> = {
        list_agents: { type: "agents", agents: [COORD, WORKER] },
        list_messages: { type: "messages", messages: [] },
        list_pending_permissions: { type: "permissions", requests: [] },
        list_feed: { type: "feed", entries: [] },
        list_reports: { type: "reports", reports: [] },
        list_questions: { type: "questions", questions: [] },
        list_queued_prompts: { type: "queued_prompts", prompts: [] },
        list_preview_servers: { type: "preview_servers", servers: [] },
        tail_events: { type: "agent_events", events: [] },
        list_preview_screenshots: { type: "attachments", attachments: [] },
      };
      const output = answers[type] ?? { type: "done" };
      reply({ type: "response", id: message.id, outcome: { status: "success", output } });
    };
    const client = createDaemonClient({
      token: "test-token",
      autoReconnect: false,
      createSocket: () => socket as unknown as WebSocket,
    });
    client.start();
    return client;
  }

  const client = signal<DaemonClient>(connect(() => ready.set(true)));

  return (
    <View class="flex-1">
      <View class="flex-row items-center gap-2 px-2 py-1 flex-none">
        <Button
          label="Save project"
          size="sm"
          testID="harness-resave"
          onPress={() => project.set({ ...project(), name: `${project().name}!` })}
        />
        <Button
          label="Save agents"
          size="sm"
          testID="harness-resave-agent"
          onPress={() => {
            saves += 1;
            for (const agent of [COORD, WORKER]) {
              const saved = { ...agent, name: `${agent.name} ${saves}` };
              push({ type: "event", event: { type: "agent_saved", agent: saved } });
            }
          }}
        />
        <Button
          label="Replace client"
          size="sm"
          testID="harness-replace-client"
          onPress={() => {
            // Handed over once welcomed, as the app does.
            const previous = client();
            const next: DaemonClient = connect(() => {
              client.set(next);
              previous.dispose();
            });
          }}
        />
        <Button
          label="Push event"
          size="sm"
          testID="harness-push-event"
          onPress={() =>
            push({
              type: "event",
              event: {
                type: "agent_event_appended",
                event: {
                  agent_id: WORKER.id,
                  seq: 100 + generation,
                  at: 1,
                  kind: { type: "assistant_text", text: `from client ${generation}` },
                },
              },
            })
          }
        />
        <Text testID="harness-reads">{`reads feed=${count("list_feed")} agents=${count("list_agents")}`}</Text>
        <Text>{`timeline reads ${count("tail_events")}`}</Text>
        <Text>{`agent reads questions=${count("list_questions")} queued=${count("list_queued_prompts")} models=${count("list_models")} preview=${count("list_preview_servers")}`}</Text>
        <Text>{`name ${project().name}`}</Text>
      </View>
      <If when={ready()}>
        <View class="flex-1 min-h-0">
          <WorkspaceScreen project={project()} client={client()} onBack={() => undefined} />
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

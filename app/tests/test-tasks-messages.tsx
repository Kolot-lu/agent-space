import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import type {
  Agent,
  ClientMessage,
  Event,
  Message,
  ServerMessage,
  Task,
} from "../src/generated";
import {
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  WorkspaceScreen,
} from "../src/features/workspace";
import { Button } from "../src/ui";

const PROJECT = SAMPLE_WORKSPACE_PROJECT.id;
const BACKEND = SAMPLE_AGENTS.find((a) => a.name === "backend")!;
const FRONTEND = SAMPLE_AGENTS.find((a) => a.name === "frontend")!;

const INITIAL_TASKS: Task[] = [
  {
    id: "11111111-1111-4111-8111-111111111101",
    project_id: PROJECT,
    title: "Orders search",
    spec: {
      description: "Add search",
      steps: [],
      files: [],
      acceptance: [],
    },
    role: "backend",
    status: { type: "todo" },
    assignee: BACKEND.id,
    depends_on: [],
    active_ms: 0,
  },
  {
    id: "11111111-1111-4111-8111-111111111102",
    project_id: PROJECT,
    title: "Checkout UI",
    spec: {
      description: "Build checkout",
      steps: [],
      files: [],
      acceptance: [],
    },
    role: "frontend",
    status: { type: "in_progress" },
    assignee: FRONTEND.id,
    depends_on: [],
    active_ms: 0,
    summary: "Cart store wired",
  },
];

const INITIAL_MESSAGES: Message[] = [
  {
    id: "22222222-2222-4222-8222-222222222201",
    project_id: PROJECT,
    from: { type: "agent", id: BACKEND.id },
    to: { type: "agent", id: FRONTEND.id },
    kind: "answer",
    subject: "Currency is required",
    body: "Send cart.currency with the order.",
    created_at: 1_700_000_000_200,
  },
  {
    id: "22222222-2222-4222-8222-222222222202",
    project_id: PROJECT,
    from: { type: "agent", id: FRONTEND.id },
    to: { type: "agent", id: BACKEND.id },
    kind: "question",
    subject: "Is currency required?",
    body: "Checkout gets 422 without it.",
    created_at: 1_700_000_000_100,
    read_at: 1_700_000_000_150,
  },
];

/**
 * Fake-socket harness for Tasks board and Messages timeline.
 */
function Harness() {
  const socket = new FakeWebSocket({ autoOpen: true });
  const agents = signal<Agent[]>([...SAMPLE_AGENTS]);
  const tasks = signal<Task[]>([...INITIAL_TASKS]);
  const messages = signal<Message[]>([...INITIAL_MESSAGES]);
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
    if (command.type === "list_tasks") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "tasks", tasks: tasks() },
        },
      });
      return;
    }
    if (command.type === "get_overlaps") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "overlaps", overlaps: [] },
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
          output: { type: "messages", messages: messages() },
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
    reply({
      type: "response",
      id,
      outcome: { status: "success", output: { type: "done" } },
    });
  }

  function reply(message: ServerMessage): void {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
  }

  function pushEvent(event: Event): void {
    reply({ type: "event", event });
  }

  function moveOrdersToProgress(): void {
    const current = tasks().find(
      (t) => t.id === "11111111-1111-4111-8111-111111111101",
    );
    if (current == null) {
      return;
    }
    const updated: Task = {
      ...current,
      status: { type: "in_progress" },
      title: "Orders search",
    };
    tasks.set(tasks().map((t) => (t.id === updated.id ? updated : t)));
    pushEvent({ type: "task_saved", task: updated });
  }

  function pushNewMessage(): void {
    const next: Message = {
      id: "22222222-2222-4222-8222-222222222299",
      project_id: PROJECT,
      from: { type: "user" },
      to: { type: "broadcast" },
      kind: "note",
      subject: "Fresh note",
      body: "Just arrived at the top.",
      created_at: 1_700_000_000_900,
    };
    messages.set([next, ...messages()]);
    pushEvent({ type: "message_saved", message: next });
  }

  client.start();

  return (
    <View class="flex-1">
      <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border flex-none flex-wrap">
        <Button
          label="Move orders to progress"
          size="sm"
          testID="tasks-sim-progress"
          onPress={moveOrdersToProgress}
        />
        <Button
          label="Push message"
          size="sm"
          testID="messages-sim-push"
          onPress={pushNewMessage}
        />
        <Text class="text-[12px] text-muted-foreground">
          {ready() ? "ready" : "connecting"}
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

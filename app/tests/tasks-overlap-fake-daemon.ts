import { PROTOCOL_VERSION } from "../src/api/constants";
import type { FakeWebSocket } from "../src/api/fake-socket";
import type {
  ClientMessage,
  Event,
  Overlap,
  ServerMessage,
  Task,
} from "../src/generated";

export type TasksOverlapDaemon = {
  readonly tasks: () => Task[];
  readonly overlaps: () => Overlap[];
  readonly setOverlaps: (overlaps: Overlap[]) => void;
  readonly pushTaskSaved: (task: Task) => void;
  readonly pushOverlapsChanged: () => void;
};

/**
 * Binds fake-socket handlers for the tasks overlap harness.
 */
export function bindTasksOverlapFakeDaemon(args: {
  readonly socket: FakeWebSocket;
  readonly agents: readonly import("../src/generated").Agent[];
  readonly initialTasks: readonly Task[];
  readonly initialOverlaps: readonly Overlap[];
  readonly onReady: () => void;
}): TasksOverlapDaemon {
  let tasks = [...args.initialTasks];
  let overlaps = [...args.initialOverlaps];

  const originalSend = args.socket.send.bind(args.socket);
  args.socket.send = (data: string) => {
    originalSend(data);
    void handle(data);
  };

  async function handle(raw: string): Promise<void> {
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
      queueMicrotask(() => args.onReady());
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
          output: { type: "agents", agents: [...args.agents] },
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
          output: { type: "tasks", tasks },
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
          output: { type: "overlaps", overlaps },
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
    queueMicrotask(() =>
      args.socket.simulateMessage(JSON.stringify(message)),
    );
  }

  function pushEvent(event: Event): void {
    reply({ type: "event", event });
  }

  return {
    tasks: () => tasks,
    overlaps: () => overlaps,
    setOverlaps: (next) => {
      overlaps = next;
    },
    pushTaskSaved: (task) => {
      tasks = tasks.map((item) => (item.id === task.id ? task : item));
      pushEvent({ type: "task_saved", task });
    },
    pushOverlapsChanged: () => {
      const projectId = tasks[0]?.project_id;
      if (projectId == null) {
        return;
      }
      pushEvent({ type: "overlaps_changed", project_id: projectId });
    },
  };
}

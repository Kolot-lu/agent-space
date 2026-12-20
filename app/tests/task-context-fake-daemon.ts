import type { FakeWebSocket } from "../src/api/fake-socket";
import type { ClientMessage, ServerMessage, TaskContextView } from "../src/generated";
import {
  CONTEXT_TASK_EMPTY,
  CONTEXT_TASK_OTHER,
  CONTEXT_TASK_SNAPSHOT,
  liveFor,
  SNAPSHOT_MAIN,
  SNAPSHOT_OTHER,
} from "./task-context-sample";

/**
 * Adds `get_task_context` (and empty `list_rules`) on top of an existing fake.
 */
export function bindTaskContextCommands(socket: FakeWebSocket): void {
  const previous = socket.send.bind(socket);
  socket.send = (data: string) => {
    let message: ClientMessage;
    try {
      message = JSON.parse(data) as ClientMessage;
    } catch {
      previous(data);
      return;
    }
    if (message.type === "request" && message.command.type === "get_task_context") {
      socket.sent.push(data);
      reply(socket, {
        type: "response",
        id: message.id,
        outcome: {
          status: "success",
          output: {
            type: "task_context",
            context: contextFor(
              message.command.task_id,
              message.command.live,
            ),
          },
        },
      });
      return;
    }
    if (message.type === "request" && message.command.type === "list_rules") {
      socket.sent.push(data);
      reply(socket, {
        type: "response",
        id: message.id,
        outcome: {
          status: "success",
          output: { type: "rules", rules: [] },
        },
      });
      return;
    }
    if (
      message.type === "request" &&
      (message.command.type === "list_rule_conflicts" ||
        message.command.type === "list_stale_rules")
    ) {
      socket.sent.push(data);
      reply(socket, {
        type: "response",
        id: message.id,
        outcome: {
          status: "success",
          output:
            message.command.type === "list_rule_conflicts"
              ? { type: "rule_conflicts", pairs: [] }
              : { type: "stale_rules", rules: [] },
        },
      });
      return;
    }
    previous(data);
  };
}

function contextFor(taskId: string, live: boolean): TaskContextView | null {
  if (live) {
    return liveFor(taskId);
  }
  if (taskId === CONTEXT_TASK_SNAPSHOT) {
    return SNAPSHOT_MAIN;
  }
  if (taskId === CONTEXT_TASK_OTHER) {
    return SNAPSHOT_OTHER;
  }
  if (taskId === CONTEXT_TASK_EMPTY) {
    return null;
  }
  return null;
}

function reply(socket: FakeWebSocket, message: ServerMessage): void {
  queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
}

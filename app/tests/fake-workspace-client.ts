import { signal, untracked } from "nsh";
import { createDaemonClient } from "../src/api";
import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import type { ClientMessage, Command, RequestId, ServerMessage } from "../src/generated";
import { SAMPLE_AGENTS } from "../src/features/workspace";

/**
 * Daemon client over a fake socket for workspace harnesses. `answer` returns the output of a
 * command, or null for the defaults (sample agents, no tasks, no permissions, `done`).
 * `{ failure: message }` refuses the command with that error; `{ hold: true }` leaves it
 * unanswered until `release` is called (oldest first, with an output or a failure).
 */
export function createFakeWorkspaceClient(answer: (command: Command) => object | null) {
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
    handle(data);
  };

  function reply(message: ServerMessage): void {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
  }

  const held: RequestId[] = [];

  function answerHeld(result: object): void {
    const id = held.shift();
    if (id == null) {
      return;
    }
    if ("failure" in result) {
      const error = { code: "conflict", message: String(result.failure) };
      reply({ type: "response", id, outcome: { status: "failure", error: error as never } });
      return;
    }
    reply({ type: "response", id, outcome: { status: "success", output: result as never } });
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
    const known = untracked(() => answer(command));
    if (known != null && "hold" in known) {
      held.push(id);
      return;
    }
    if (known != null && "failure" in known) {
      const error = { code: "conflict", message: String(known.failure) };
      reply({ type: "response", id, outcome: { status: "failure", error: error as never } });
      return;
    }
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

  client.start();
  return { client, ready, reply, release: answerHeld };
}

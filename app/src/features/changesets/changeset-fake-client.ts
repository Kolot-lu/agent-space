import { signal } from "nsh";
import { createDaemonClient, type DaemonClient } from "../../api";
import { PROTOCOL_VERSION } from "../../api/constants";
import { FakeWebSocket } from "../../api/fake-socket";
import type { Command, CommandOutput, Event } from "../../generated";
import type { FakeReply } from "../questions/question-fake-client";

export type { FakeReply };

/**
 * Changeset harness daemon with command replies and injected events.
 */
export function createChangesetFakeClient(
  onCommand: (command: Command) => FakeReply,
): {
  readonly client: DaemonClient;
  readonly ready: () => boolean;
  readonly emit: (event: Event) => void;
} {
  const socket = new FakeWebSocket({ autoOpen: true });
  const ready = signal(false);
  const client = createDaemonClient({
    token: "changeset-harness",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });
  socket.send = (payload) => handle(payload);

  function handle(payload: string): void {
    const message = readMessage(payload);
    if (message == null) {
      return;
    }
    if (message.type === "hello") {
      replyWelcome();
      return;
    }
    if (message.type === "request" && "id" in message && "command" in message) {
      replyCommand(message.id, onCommand(message.command));
    }
  }

  function replyWelcome(): void {
    later({
      type: "welcome",
      protocol_version: PROTOCOL_VERSION,
      daemon_version: "changeset-harness",
    });
    queueMicrotask(() => ready.set(true));
  }

  function replyCommand(id: number, result: FakeReply): void {
    if ("fail" in result) {
      later({
        type: "response",
        id,
        outcome: {
          status: "failure",
          error: { code: "internal", message: result.fail },
        },
      });
      return;
    }
    later({
      type: "response",
      id,
      outcome: { status: "success", output: result.ok as CommandOutput },
    });
  }

  function later(body: unknown): void {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(body)));
  }

  client.start();
  return {
    client,
    ready: () => ready(),
    emit: (event) => later({ type: "event", event }),
  };
}

function readMessage(payload: string): {
  readonly type: string;
  readonly id: number;
  readonly command: Command;
} | null {
  try {
    return JSON.parse(payload) as {
      readonly type: string;
      readonly id: number;
      readonly command: Command;
    };
  } catch {
    return null;
  }
}

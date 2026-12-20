import { signal } from "nsh";
import { createDaemonClient, type DaemonClient } from "../../api";
import { PROTOCOL_VERSION } from "../../api/constants";
import { FakeWebSocket } from "../../api/fake-socket";
import type {
  ClientMessage,
  Command,
  CommandOutput,
  ServerMessage,
} from "../../generated";

export type FakeReply =
  | { readonly ok: CommandOutput }
  | { readonly fail: string };

/**
 * Question harness client: welcome on hello, then `onCommand`.
 */
export function createQuestionFakeClient(
  onCommand: (command: Command) => FakeReply,
): { readonly client: DaemonClient; readonly ready: () => boolean } {
  const link = new FakeWebSocket({ autoOpen: true });
  const ready = signal(false);
  const client = createDaemonClient({
    token: "question-harness",
    autoReconnect: false,
    createSocket: () => link as unknown as WebSocket,
  });
  link.send = (payload: string) => {
    dispatch(payload);
  };

  function dispatch(payload: string): void {
    const parsed = parseClient(payload);
    if (parsed == null) {
      return;
    }
    if (parsed.type === "hello") {
      welcome();
      return;
    }
    if (parsed.type !== "request") {
      return;
    }
    answerRequest(parsed.id, onCommand(parsed.command));
  }

  function welcome(): void {
    push({
      type: "welcome",
      protocol_version: PROTOCOL_VERSION,
      daemon_version: "question-harness",
    });
    queueMicrotask(() => ready.set(true));
  }

  function answerRequest(id: number, result: FakeReply): void {
    if ("fail" in result) {
      push({
        type: "response",
        id,
        outcome: {
          status: "failure",
          error: { code: "internal", message: result.fail },
        },
      });
      return;
    }
    push({
      type: "response",
      id,
      outcome: { status: "success", output: result.ok },
    });
  }

  function push(message: ServerMessage): void {
    queueMicrotask(() => link.simulateMessage(JSON.stringify(message)));
  }

  client.start();
  return { client, ready: () => ready() };
}

function parseClient(payload: string): ClientMessage | null {
  try {
    return JSON.parse(payload) as ClientMessage;
  } catch {
    return null;
  }
}

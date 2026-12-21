import { createDaemonClient, type DaemonClient } from "../../../api";
import { PROTOCOL_VERSION } from "../../../api/constants";
import { FakeWebSocket } from "../../../api/fake-socket";
import type {
  ClientMessage,
  Command,
  CommandOutput,
  Event,
  RequestId,
  ServerMessage,
} from "../../../generated";

export type FeedFakeDaemon = {
  readonly client: DaemonClient;
  readonly replyOk: (id: RequestId, output: CommandOutput) => void;
  readonly pushEvent: (event: Event) => void;
  readonly start: (onReady: () => void) => void;
};

/**
 * In-memory daemon for Feed harnesses: hello, request dispatch, event push.
 */
export function createFeedFakeDaemon(
  handle: (
    command: Command,
    id: RequestId,
    replyOk: (id: RequestId, output: CommandOutput) => void,
  ) => boolean,
): FeedFakeDaemon {
  const socket = new FakeWebSocket({ autoOpen: true });
  const client = createDaemonClient({
    token: "test-token",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });
  let ready: (() => void) | undefined;

  const originalSend = socket.send.bind(socket);
  socket.send = (data: string) => {
    originalSend(data);
    void onMessage(data);
  };

  async function onMessage(raw: string): Promise<void> {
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
      queueMicrotask(() => ready?.());
      return;
    }
    if (message.type !== "request") {
      return;
    }
    if (!handle(message.command, message.id, replyOk)) {
      replyOk(message.id, { type: "done" });
    }
  }

  function replyOk(id: RequestId, output: CommandOutput): void {
    reply({
      type: "response",
      id,
      outcome: { status: "success", output },
    });
  }

  function reply(message: ServerMessage): void {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
  }

  function pushEvent(event: Event): void {
    reply({ type: "event", event });
  }

  return {
    client,
    replyOk,
    pushEvent,
    start: (onReady) => {
      ready = onReady;
      client.start();
    },
  };
}

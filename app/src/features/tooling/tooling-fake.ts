import { signal } from "nsh";
import { createDaemonClient, type DaemonClient } from "../../api";
import { PROTOCOL_VERSION } from "../../api/constants";
import { FakeWebSocket } from "../../api/fake-socket";
import type { ChangesetDto, Command, CommandOutput, Event } from "../../generated";

export type FakeReply = CommandOutput | { readonly fail: string };

export type ToolingFake = {
  readonly client: DaemonClient;
  readonly ready: () => boolean;
  readonly commandLog: () => string;
  readonly emit: (event: Event) => void;
};

/** In-memory `/ui` daemon used by MCP and Skills harnesses. */
export function createToolingFake(
  token: string,
  answer: (command: Command) => FakeReply,
): ToolingFake {
  const socket = new FakeWebSocket({ autoOpen: true });
  const ready = signal(false);
  const commandLog = signal("");
  const client = createDaemonClient({
    token,
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });
  socket.send = (payload: string) => {
    handle(payload);
  };

  function handle(payload: string): void {
    const message = JSON.parse(payload) as {
      command?: Command;
      id?: number;
      type?: string;
    };
    if (message.type === "hello") {
      queueMicrotask(() => {
        socket.simulateMessage(
          JSON.stringify({
            daemon_version: token,
            protocol_version: PROTOCOL_VERSION,
            type: "welcome",
          }),
        );
        ready.set(true);
      });
      return;
    }
    if (message.type === "request" && message.id != null && message.command) {
      commandLog.update((prev) =>
        prev === ""
          ? JSON.stringify(message.command)
          : `${prev}\n${JSON.stringify(message.command)}`,
      );
      reply(message.id, answer(message.command));
    }
  }

  function reply(id: number, output: FakeReply): void {
    queueMicrotask(() => {
      socket.simulateMessage(JSON.stringify(frame(id, output)));
    });
  }

  function later(event: Event): void {
    queueMicrotask(() => {
      socket.simulateMessage(JSON.stringify({ event, type: "event" }));
    });
  }

  client.start();
  return {
    client,
    ready: () => ready(),
    commandLog: () => commandLog(),
    emit: later,
  };
}

/** Drops one pending changeset and returns the changeset output. */
export function settleChange(
  pending: ChangesetDto[],
  id: string,
  fallback: ChangesetDto,
): { readonly next: ChangesetDto[]; readonly output: CommandOutput } {
  const sheet = pending.find((item) => item.id === id);
  return {
    next: pending.filter((item) => item.id !== id),
    output: { type: "changeset", changeset: sheet ?? fallback },
  };
}

function frame(id: number, output: FakeReply): object {
  if ("fail" in output) {
    return {
      id,
      outcome: {
        error: { code: "bad_request", message: output.fail },
        status: "failure",
      },
      type: "response",
    };
  }
  return {
    id,
    outcome: { output, status: "success" },
    type: "response",
  };
}

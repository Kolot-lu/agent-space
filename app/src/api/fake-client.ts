import { expect } from "nsh/test";
import type { Command, ErrorCode, Outcome } from "../generated";
import { createDaemonClient, type DaemonClient } from "./client";
import { PROTOCOL_VERSION } from "./constants";
import { DaemonError } from "./errors";
import { FakeWebSocket } from "./fake-socket";

/** Tiny delay for fake-socket races in unit tests. */
export function wait(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

/**
 * Daemon client on a {@link FakeWebSocket} that sent its hello and waits for the daemon's answer.
 */
export async function startedClient(): Promise<{
  client: DaemonClient;
  socket: FakeWebSocket;
}> {
  const socket = new FakeWebSocket({ autoOpen: true });
  const client = createDaemonClient({
    token: "secret",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });
  client.start();
  await wait(20);
  return { client, socket };
}

/**
 * Daemon client on a {@link FakeWebSocket}, already past `welcome`.
 */
export async function openedClient(): Promise<{
  client: DaemonClient;
  socket: FakeWebSocket;
}> {
  const { client, socket } = await startedClient();
  socket.simulateMessage(
    JSON.stringify({
      type: "welcome",
      protocol_version: PROTOCOL_VERSION,
      daemon_version: "0.0.0-test",
    }),
  );
  await wait(10);
  return { client, socket };
}

/**
 * Replies to the latest client request and returns the captured command.
 */
export async function exchange(
  socket: FakeWebSocket,
  pending: Promise<unknown>,
  output: Outcome,
): Promise<Command> {
  await wait(10);
  const request = JSON.parse(socket.sent[socket.sent.length - 1]!) as {
    type: string;
    id: number;
    command: Command;
  };
  expect(request.type).toBe("request");
  socket.simulateMessage(
    JSON.stringify({ type: "response", id: request.id, outcome: output }),
  );
  await pending;
  return request.command;
}

/**
 * Completes `pending` with a failure outcome and asserts a {@link DaemonError}.
 */
export async function expectDaemonFailure(
  socket: FakeWebSocket,
  pending: Promise<unknown>,
  message: string,
  code: ErrorCode = "internal",
): Promise<void> {
  await exchange(socket, pending.catch(() => undefined), {
    status: "failure",
    error: { code, message },
  });
  try {
    await pending;
    expect(false).toBe(true);
  } catch (err) {
    expectDaemonError(err, message);
  }
}

/** Asserts `err` is a {@link DaemonError} whose message equals or contains `expected`. */
export function expectDaemonError(
  err: unknown,
  expected: string,
  mode: "equals" | "contains" = "equals",
): void {
  expect(err instanceof DaemonError).toBe(true);
  const text = (err as DaemonError).message;
  if (mode === "contains") {
    expect(text).toContain(expected);
    return;
  }
  expect(text).toBe(expected);
}

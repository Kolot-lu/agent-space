import { expect, test } from "nsh/test";
import { createDaemonClient, type DaemonClient } from "./client";
import { FakeWebSocket } from "./fake-socket";

function wait(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

/** A client of a daemon that welcomes every socket; the test drops them. */
function droppable(stableMs: number) {
  const sockets: FakeWebSocket[] = [];
  const drops: { reason: string; retryMs: number | null }[] = [];
  const client: DaemonClient = createDaemonClient({
    token: "t",
    url: "ws://fake/ui",
    backoffMs: [5, 10, 20],
    stableMs,
    onDrop: (drop) => drops.push(drop),
    createSocket: () => {
      const socket = new FakeWebSocket();
      sockets.push(socket);
      const send = socket.send.bind(socket);
      socket.send = (data: string) => {
        send(data);
        void Promise.resolve().then(() =>
          socket.simulateMessage(
            JSON.stringify({ type: "welcome", protocol_version: 1, daemon_version: "1" }),
          ),
        );
      };
      return socket as unknown as WebSocket;
    },
  });
  /** Drops the current socket and waits for the next welcome. */
  async function drop(): Promise<void> {
    const count = sockets.length;
    sockets[count - 1]!.simulateDrop(1006, "", "Space limit exceeded");
    // Timers can fire late: wait for the new socket, not for a fixed time.
    while (sockets.length === count) {
      await wait(5);
    }
    // Set after the welcome, so it ends after the client's own stable timer of 30 ms.
    await wait(60);
  }
  return { client, drops, drop, sockets };
}

test("a daemon that drops after every welcome gets growing waits up to the cap", async () => {
  const warnings: unknown[] = [];
  const warn = console.warn;
  console.warn = (message: unknown) => {
    warnings.push(message);
  };
  const run = droppable(60_000);
  try {
    run.client.start();
    await wait(20);
    for (let i = 0; i < 5; i += 1) {
      await run.drop();
    }
  } finally {
    console.warn = warn;
    run.client.dispose();
  }
  expect(run.drops.map((drop) => drop.retryMs)).toEqual([5, 10, 20, 20, 20]);
  expect(run.drops[0]!.reason).toBe("code 1006, Space limit exceeded");
  expect(warnings).toHaveLength(5);
  expect(warnings[0]).toBe("kas: daemon connection lost: code 1006, Space limit exceeded");
});

test("a connection that stayed open starts the waits over", async () => {
  const run = droppable(30);
  run.client.start();
  await wait(20);
  await run.drop();
  await run.drop();
  run.client.dispose();
  expect(run.drops.map((drop) => drop.retryMs)).toEqual([5, 5]);
});

test("a socket that never got a welcome is not reported as a drop", async () => {
  const run = droppable(60_000);
  run.client.start();
  run.sockets[0]!.simulateDrop(1006, "", "refused");
  await wait(1);
  run.client.dispose();
  expect(run.drops).toEqual([]);
});

import { expect, test } from "nsh/test";
import { createDaemonClient } from "./client";
import { PROTOCOL_VERSION } from "./constants";
import { FakeWebSocket } from "./fake-socket";
import { DaemonError } from "./errors";

function waitFor(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

test("sends hello and correlates list_projects response", async () => {
  const socket = new FakeWebSocket({ autoOpen: true });
  const statuses: string[] = [];
  const client = createDaemonClient({
    token: "secret",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
    onStatus: (status) => statuses.push(status),
  });
  client.start();
  await waitFor(20);
  expect(socket.sent.length).toBe(1);
  const hello = JSON.parse(socket.sent[0]!) as {
    type: string;
    protocol_version: number;
    token: string;
  };
  expect(hello.type).toBe("hello");
  expect(hello.protocol_version).toBe(PROTOCOL_VERSION);
  expect(hello.token).toBe("secret");

  socket.simulateMessage(
    JSON.stringify({
      type: "welcome",
      protocol_version: PROTOCOL_VERSION,
      daemon_version: "0.0.0-test",
    }),
  );
  await waitFor(10);
  expect(client.status).toBe("open");
  expect(statuses).toContain("authenticating");
  expect(statuses).toContain("open");

  const pending = client.request({ type: "list_projects" });
  await waitFor(10);
  expect(socket.sent.length).toBe(2);
  const request = JSON.parse(socket.sent[1]!) as {
    type: string;
    id: number;
    command: { type: string };
  };
  expect(request.type).toBe("request");
  expect(request.id).toBe(1);
  expect(request.command.type).toBe("list_projects");

  socket.simulateMessage(
    JSON.stringify({
      type: "response",
      id: 1,
      outcome: { status: "success", output: { type: "projects", projects: [] } },
    }),
  );
  const outcome = await pending;
  expect(outcome.status).toBe("success");
  if (outcome.status === "success") {
    expect(outcome.output.type).toBe("projects");
  }
  client.dispose();
});

test("maps rejected hello to DaemonError", async () => {
  const socket = new FakeWebSocket({ autoOpen: true });
  let seen: DaemonError | null = null;
  const client = createDaemonClient({
    token: "bad",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
    onError: (error) => {
      seen = error;
    },
  });
  client.start();
  await waitFor(20);
  socket.simulateMessage(
    JSON.stringify({
      type: "rejected",
      error: { code: "unauthorized", message: "invalid ui token" },
    }),
  );
  await waitFor(10);
  expect(seen).not.toBe(null);
  expect(seen!.kind).toBe("unauthorized");
  expect(seen!.code).toBe("unauthorized");
  client.dispose();
});

test("delivers pushed events to subscribers", async () => {
  const socket = new FakeWebSocket({ autoOpen: true });
  const events: string[] = [];
  const client = createDaemonClient({
    token: "secret",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });
  client.subscribe((event) => events.push(event.type));
  client.start();
  await waitFor(20);
  socket.simulateMessage(
    JSON.stringify({
      type: "welcome",
      protocol_version: PROTOCOL_VERSION,
      daemon_version: "0.0.0-test",
    }),
  );
  socket.simulateMessage(JSON.stringify({ type: "event", event: { type: "resync" } }));
  await waitFor(10);
  expect(events).toEqual(["resync"]);
  client.dispose();
});

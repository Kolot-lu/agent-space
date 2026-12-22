import { expect, test } from "nsh/test";
import type { ControlEvent } from "../generated";
import { PROTOCOL_VERSION } from "./constants";
import { FakeWebSocket } from "./fake-socket";
import { wait } from "./fake-client";
import { createSidecarClient } from "./sidecar-client";
import { deviceOps } from "./sidecar-ops";

const RECORD = {
  id: "dev1",
  name: "vps",
  daemon_key: "a2V5",
  transport: { kind: "direct", url: "wss://vps.example.invalid:7420" },
  permission: "full",
  added_at: 1,
} as const;

function welcome(socket: FakeWebSocket): void {
  socket.simulateMessage(
    JSON.stringify({ type: "welcome", protocol_version: PROTOCOL_VERSION, sidecar_version: "0.0.0" }),
  );
}

async function opened() {
  const sockets: FakeWebSocket[] = [];
  const client = createSidecarClient({
    token: "sidecar-secret",
    createSocket: () => {
      const socket = new FakeWebSocket({ autoOpen: true });
      sockets.push(socket);
      return socket as unknown as WebSocket;
    },
  });
  client.start();
  await wait(20);
  welcome(sockets[0]!);
  await wait(10);
  return { client, sockets };
}

test("hello carries the sidecar token and the link opens on welcome", async () => {
  const { client, sockets } = await opened();
  const hello = JSON.parse(sockets[0]!.sent[0]!) as { type: string; token: string };
  expect(hello.type).toBe("hello");
  expect(hello.token).toBe("sidecar-secret");
  expect(client.status()).toBe("open");
  client.stop();
});

test("requests map to control frames and outcomes come back typed", async () => {
  const { client, sockets } = await opened();
  const ops = deviceOps(client);
  const pending = ops.add(
    "vps",
    { kind: "direct", url: "wss://vps.example.invalid:7420" },
    "ABCDE-12345",
  );
  await wait(10);
  const frame = JSON.parse(sockets[0]!.sent[1]!) as {
    type: string;
    id: number;
    request: { type: string; name: string; pair_code: string };
  };
  expect(frame.type).toBe("request");
  expect(frame.request.type).toBe("add_device");
  expect(frame.request.pair_code).toBe("ABCDE-12345");
  sockets[0]!.simulateMessage(
    JSON.stringify({
      type: "response",
      id: frame.id,
      outcome: { status: "success", output: { type: "device", device: RECORD } },
    }),
  );
  expect((await pending).id).toBe("dev1");
  client.stop();
});

test("a failure outcome becomes a DaemonError with the daemon's text", async () => {
  const { client, sockets } = await opened();
  const pending = deviceOps(client).remove("dev1", true);
  await wait(10);
  const frame = JSON.parse(sockets[0]!.sent[1]!) as { id: number; request: { revoke_remote: boolean } };
  expect(frame.request.revoke_remote).toBe(true);
  sockets[0]!.simulateMessage(
    JSON.stringify({
      type: "response",
      id: frame.id,
      outcome: { status: "failure", error: { code: "not_found", message: "no such device" } },
    }),
  );
  let message = "";
  try {
    await pending;
  } catch (error) {
    message = (error as Error).message;
  }
  expect(message).toBe("no such device");
  client.stop();
});

test("status events reach subscribers", async () => {
  const { client, sockets } = await opened();
  const seen: ControlEvent[] = [];
  client.subscribe((event) => seen.push(event));
  sockets[0]!.simulateMessage(
    JSON.stringify({
      type: "event",
      event: { type: "device_status_changed", device: "dev1", status: { state: "online", path: "ssh", rtt_ms: 12 } },
    }),
  );
  expect(seen.length).toBe(1);
  expect(seen[0]!.device).toBe("dev1");
  client.stop();
});

test("a dropped socket reconnects with backoff and reports the link", async () => {
  const { client, sockets } = await opened();
  const links: boolean[] = [];
  client.onLink((up) => links.push(up));
  sockets[0]!.close();
  expect(links).toEqual([false]);
  await wait(350);
  expect(sockets.length).toBe(2);
  welcome(sockets[1]!);
  await wait(10);
  expect(links).toEqual([false, true]);
  client.stop();
});

test("requests fail fast while the link is down", async () => {
  const client = createSidecarClient({ token: "t", createSocket: () => new FakeWebSocket({ autoOpen: false }) as unknown as WebSocket });
  let kind = "";
  try {
    await client.request({ type: "list_devices" });
  } catch (error) {
    kind = (error as { kind: string }).kind;
  }
  expect(kind).toBe("disconnected");
});

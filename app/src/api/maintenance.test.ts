import { expect, test } from "nsh/test";
import { PROTOCOL_VERSION } from "./constants";
import { startedClient, wait } from "./fake-client";
import { FakeWebSocket } from "./fake-socket";
import { createMaintenanceSession, isMaintenanceFrame } from "./maintenance";

const HELLO = { maintenance_hello: { server_protocol: 7, daemon_version: "1.1.0", build_id: "abc" } };
const STATUS = {
  daemon_version: "1.1.0",
  phase: "ready",
  available: "1.2.0",
  can_install: true,
  reason: null,
};

test("frames are recognised by their key", () => {
  expect(isMaintenanceFrame(HELLO)).toBe(true);
  expect(isMaintenanceFrame({ maintenance_status: STATUS })).toBe(true);
  expect(isMaintenanceFrame({ type: "welcome" })).toBe(false);
  expect(isMaintenanceFrame(null)).toBe(false);
});

test("hello resolves from the frame and requests get the next reply", async () => {
  const sent: string[] = [];
  const session = createMaintenanceSession((text) => sent.push(text));
  const hello = session.hello();
  session.onFrame(HELLO);
  await expect(hello).resolves.toEqual(HELLO.maintenance_hello);

  const status = session.status();
  const check = session.check();
  const apply = session.apply("1.2.0");
  expect(sent.map((t) => JSON.parse(t))).toEqual([
    { maintenance: "status" },
    { maintenance: "check" },
    { maintenance: "apply", version: "1.2.0" },
  ]);
  session.onFrame({ maintenance_status: STATUS as never });
  session.onFrame({ maintenance_status: { ...STATUS, phase: "downloading" } as never });
  session.onFrame({ maintenance_status: { ...STATUS, phase: "applying" } as never });
  await expect(status).resolves.toMatchObject({ phase: "ready" });
  await expect(check).resolves.toMatchObject({ phase: "downloading" });
  await expect(apply).resolves.toMatchObject({ phase: "applying" });
});

test("hello is null when the daemon sends none", async () => {
  const session = createMaintenanceSession(() => undefined);
  await expect(session.hello(10)).resolves.toEqual(null);
});

test("closing rejects requests that wait for a reply", async () => {
  const session = createMaintenanceSession(() => undefined);
  const pending = session.status();
  session.close();
  await expect(pending).rejects.toThrow("maintenance session closed");
});

test("client keeps the socket open after a version mismatch and relays frames", async () => {
  const { client, socket } = await startedClient();
  socket.simulateMessage(
    JSON.stringify({
      type: "rejected",
      error: { code: "version_mismatch", message: `protocol ${PROTOCOL_VERSION} not supported` },
    }),
  );
  socket.simulateMessage(JSON.stringify(HELLO));
  await wait(5);
  expect(client.status).toBe("error");
  expect(socket.readyState).toBe(FakeWebSocket.OPEN);
  await expect(client.maintenance.hello()).resolves.toEqual(HELLO.maintenance_hello);

  const apply = client.maintenance.apply("1.2.0");
  expect(JSON.parse(socket.sent[socket.sent.length - 1]!)).toEqual({
    maintenance: "apply",
    version: "1.2.0",
  });
  socket.simulateMessage(JSON.stringify({ maintenance_status: { ...STATUS, phase: "applying" } }));
  await expect(apply).resolves.toMatchObject({ phase: "applying" });
  client.dispose();
});

test("other rejections still close the socket", async () => {
  const { client, socket } = await startedClient();
  socket.simulateMessage(
    JSON.stringify({ type: "rejected", error: { code: "unauthorized", message: "no" } }),
  );
  await wait(5);
  expect(socket.readyState).toBe(FakeWebSocket.CLOSED);
  client.dispose();
});

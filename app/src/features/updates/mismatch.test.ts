import { expect, test } from "nsh/test";
import { startedClient, wait } from "../../api/fake-client";
import type { FakeWebSocket } from "../../api/fake-socket";
import { createMismatchController } from "./mismatch";
import { mismatchedClient as mismatched } from "./test-support";

const status = (patch: object) =>
  JSON.stringify({
    maintenance_status: {
      daemon_version: "0.7.4",
      phase: "ready",
      available: "0.8.0",
      can_install: true,
      reason: null,
      ...patch,
    },
  });

const lastSent = (socket: FakeWebSocket) => JSON.parse(socket.sent[socket.sent.length - 1]!);

test("an older daemon is offered an update through the maintenance session", async () => {
  const { socket, client } = await mismatched(1);
  let appUpdates = 0;
  const mismatch = createMismatchController({ appProtocol: 2, updateApp: async () => void (appUpdates += 1) });
  const begun = mismatch.begin(client);
  await wait(10);
  expect(lastSent(socket)).toEqual({ maintenance: "status" });
  socket.simulateMessage(status({}));
  await begun;
  const state = mismatch.state();
  expect(state.kind).toBe("daemon_older");
  expect(state.kind === "daemon_older" && state.daemon.daemon_version).toBe("0.7.4");
  expect(state.kind === "daemon_older" && state.offer?.available).toBe("0.8.0");

  const applying = mismatch.updateDaemon();
  await wait(10);
  expect(lastSent(socket)).toEqual({ maintenance: "apply", version: "0.8.0" });
  socket.simulateMessage(status({ phase: "applying" }));
  await applying;
  const after = mismatch.state();
  expect(after.kind === "daemon_older" && after.working).toBe(true);
  expect(appUpdates).toBe(0);
  mismatch.clear();
  expect(mismatch.state().kind).toBe("none");
  client.dispose();
});

async function olderDaemon() {
  const { socket, client } = await mismatched(1);
  const mismatch = createMismatchController({ appProtocol: 2, updateApp: async () => undefined });
  const begun = mismatch.begin(client);
  await wait(10);
  return { socket, client, mismatch, begun };
}

test("an older daemon with no offer is asked to check first", async () => {
  const { socket, client, mismatch, begun } = await olderDaemon();
  socket.simulateMessage(status({ phase: "idle", available: null }));
  await wait(10);
  expect(lastSent(socket)).toEqual({ maintenance: "check" });
  socket.simulateMessage(status({ available: "0.8.0" }));
  await begun;
  const state = mismatch.state();
  expect(state.kind === "daemon_older" && state.offer?.available).toBe("0.8.0");
  client.dispose();
});

test("a daemon that cannot install says why and offers nothing to apply", async () => {
  const { socket, client, mismatch, begun } = await olderDaemon();
  socket.simulateMessage(status({ can_install: false, reason: "development build" }));
  await begun;
  const state = mismatch.state();
  expect(state.kind === "daemon_older" && state.offer?.can_install).toBe(false);
  expect(state.kind === "daemon_older" && state.offer?.reason).toBe("development build");
  client.dispose();
});

test("a newer daemon asks for an app update", async () => {
  const { client } = await mismatched(3);
  let appUpdates = 0;
  const mismatch = createMismatchController({ appProtocol: 2, updateApp: async () => void (appUpdates += 1) });
  await mismatch.begin(client);
  expect(mismatch.state().kind).toBe("daemon_newer");
  await mismatch.updateApp();
  expect(appUpdates).toBe(1);
  client.dispose();
});

test("no maintenance hello means an unknown mismatch", async () => {
  const { client, socket } = await startedClient();
  const mismatch = createMismatchController({ appProtocol: 2, updateApp: async () => undefined });
  const begun = mismatch.begin(client);
  // hello() waits 3 s for the frame; closing the socket releases it right away.
  socket.close();
  await begun;
  expect(mismatch.state().kind).toBe("unknown");
  client.dispose();
});

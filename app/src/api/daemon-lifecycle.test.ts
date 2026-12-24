import { expect, test } from "nsh/test";
import { createDaemonClient } from "./client";
import { PROTOCOL_VERSION } from "./constants";
import type { DaemonRunInfo } from "./daemon-lifecycle";
import {
  getPendingWork,
  isDaemonGone,
  keepDaemonRunning,
  runInfoOf,
  stopDaemon,
} from "./daemon-lifecycle";
import { DaemonError } from "./errors";
import { exchange, openedClient, wait } from "./fake-client";
import { FakeWebSocket } from "./fake-socket";

test("stopDaemon sends shutdown with force and reads done or busy", async () => {
  const { client, socket } = await openedClient();

  const idle = stopDaemon(client, false);
  expect(
    await exchange(socket, idle, { status: "success", output: { type: "done" } }),
  ).toEqual({ type: "shutdown", force: false });
  await expect(idle).resolves.toBe("stopped");

  const busy = stopDaemon(client, false);
  await exchange(socket, busy, {
    status: "failure",
    error: { code: "busy", message: "agents are working" },
  });
  await expect(busy).resolves.toBe("busy");

  const forced = stopDaemon(client, true);
  expect(
    await exchange(socket, forced, { status: "success", output: { type: "done" } }),
  ).toEqual({ type: "shutdown", force: true });
  await expect(forced).resolves.toBe("stopped");
});

test("keepDaemonRunning and getPendingWork use their commands", async () => {
  const { client, socket } = await openedClient();

  const keep = keepDaemonRunning(client, true);
  expect(
    await exchange(socket, keep, { status: "success", output: { type: "done" } }),
  ).toEqual({ type: "set_keep_running", keep_running: true });
  await keep;

  const work = {
    working_agents: 2,
    queued_starts: 1,
    waiting_for_limit: 0,
    commands: 1,
    merges: 0,
    updating: false,
  };
  const pending = getPendingWork(client);
  expect(
    await exchange(socket, pending, { status: "success", output: { type: "pending_work", work } }),
  ).toEqual({ type: "get_pending_work" });
  await expect(pending).resolves.toEqual(work);
});

test("the welcome tells the client who started the daemon", async () => {
  const socket = new FakeWebSocket({ autoOpen: true });
  let run: DaemonRunInfo | null = null;
  const client = createDaemonClient({
    token: "secret",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
    onWelcome: (info) => {
      run = info.run;
    },
  });
  client.start();
  await wait(20);
  socket.simulateMessage(
    JSON.stringify({
      type: "welcome",
      protocol_version: PROTOCOL_VERSION,
      daemon_version: "0.0.0-test",
      started_by: "app",
      started_at_ms: 1_700_000_000_000,
    }),
  );
  await wait(10);
  expect(run).toEqual({ startedBy: "app", startedAtMs: 1_700_000_000_000 });
  client.dispose();
});

test("an older daemon's welcome has no run info", () => {
  expect(
    runInfoOf({ type: "welcome", protocol_version: PROTOCOL_VERSION, daemon_version: "0.0.1" }),
  ).toEqual({ startedBy: null, startedAtMs: null });
});

test("isDaemonGone is true only for lost-connection errors", () => {
  expect(isDaemonGone(new DaemonError("disconnected", "gone"))).toBe(true);
  expect(isDaemonGone(new DaemonError("not_reachable", "down"))).toBe(true);
  expect(isDaemonGone(new DaemonError("spawn_failed", "no binary"))).toBe(false);
  expect(isDaemonGone(new Error("other"))).toBe(false);
});

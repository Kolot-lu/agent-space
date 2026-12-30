import { expect, test } from "nsh/test";
import { openedClient, wait } from "../../api/fake-client";
import type { FakeWebSocket } from "../../api/fake-socket";
import type { Command, Outcome } from "../../generated";
import { agentCommandHintFor } from "./agent-waiting";
import { sampleRun, sampleSnapshot } from "./sample-data";
import { createCommandsStore } from "./store";

/** Answers the latest request without waiting for the caller's whole flow. */
async function reply(socket: FakeWebSocket, outcome: Outcome): Promise<Command> {
  await wait(10);
  const request = JSON.parse(socket.sent[socket.sent.length - 1] ?? "{}") as {
    id: number;
    command: Command;
  };
  socket.simulateMessage(
    JSON.stringify({ type: "response", id: request.id, outcome }),
  );
  return request.command;
}

const LIMITS = {
  heavy_cap: 2,
  min_ram_available_percent: 15,
  max_cpu_percent: 90,
  act_ram_percent: 95,
  memory_policy: "ask" as const,
};

test("saving limits accepts `done` and refreshes the snapshot", async () => {
  const { client, socket } = await openedClient();
  const store = createCommandsStore();
  store.bindClient(client);
  const next = { ...LIMITS, act_ram_percent: 97 };
  const saving = store.setLimits(next);
  expect(
    await reply(socket, { status: "success", output: { type: "done" } }),
  ).toEqual({ type: "set_command_limits", limits: next });
  const refreshed = {
    load: {
      ram_used_percent: 40,
      ram_total_bytes: 32,
      ram_available_bytes: 20,
      swap_used_percent: 0,
      cpu_percent: 10,
      sampled_at: 1,
    },
    running_heavy: 0,
    limits: next,
    queued: 0,
  };
  await reply(socket, {
    status: "success",
    output: { type: "system_load", snapshot: refreshed },
  });
  await saving;
  expect(store.actionError()).toBeNull();
  expect(store.limits()).toEqual(next);
  client.dispose();
});

const SERVER_ARGV = ["python3", "-m", "http.server", "8765"];

function serverRun(status: Parameters<typeof sampleRun>[0]["status"]) {
  return sampleRun({
    id: "srv-1",
    agent: "agent-coord",
    argv: SERVER_ARGV,
    class: "server",
    status,
    queuedAgo: 60_000,
    startedAgo: 59_000,
  });
}

const RUNNING = serverRun({ type: "running", pid: 4242 });
const KILLED = serverRun({
  type: "killed",
  by: { type: "user" },
  reason: "done",
});

function seeded() {
  const store = createCommandsStore();
  store.seed({
    runs: [RUNNING],
    snapshot: sampleSnapshot({ ram: 40, cpu: 10, heavy: 2, queued: 0 }),
  });
  return store;
}

test("a killed event moves the run to Finished and clears the agent line", async () => {
  const { client, socket } = await openedClient();
  const store = seeded();
  store.bindClient(client);
  expect(store.groups().running.map((run) => run.id)).toEqual(["srv-1"]);
  expect(agentCommandHintFor(store.runs() ?? [], "agent-coord")?.kind).toBe("running");

  socket.simulateMessage(
    JSON.stringify({ type: "event", event: { type: "command_saved", run: KILLED } }),
  );
  await wait(10);

  expect(store.groups().running).toEqual([]);
  expect(store.groups().finished.map((run) => run.id)).toEqual(["srv-1"]);
  expect(agentCommandHintFor(store.runs() ?? [], "agent-coord")).toBeNull();
  client.dispose();
});

test("reading the list again fixes a run whose killed event was lost", async () => {
  const { client, socket } = await openedClient();
  const store = seeded();
  store.bindClient(client);

  const reading = store.refresh();
  const asked = await reply(socket, {
    status: "success",
    output: { type: "commands", commands: [KILLED] },
  });
  await reading;

  expect(asked).toEqual({
    type: "list_commands",
    include_finished: true,
  });
  expect(store.groups().running).toEqual([]);
  expect(store.groups().finished.map((run) => run.id)).toEqual(["srv-1"]);
  expect(agentCommandHintFor(store.runs() ?? [], "agent-coord")).toBeNull();
  expect(store.loading()).toBe(false);
  client.dispose();
});

test("a failed re-read keeps the list that is shown", async () => {
  const { client, socket } = await openedClient();
  const store = seeded();
  store.bindClient(client);

  const reading = store.refresh();
  await reply(socket, {
    status: "failure",
    error: { code: "internal", message: "boom" },
  });
  await reading;

  expect(store.groups().running.map((run) => run.id)).toEqual(["srv-1"]);
  expect(store.error()).toBeNull();
  client.dispose();
});

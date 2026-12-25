import { expect, test } from "nsh/test";
import { openedClient, wait } from "../../api/fake-client";
import type { FakeWebSocket } from "../../api/fake-socket";
import type { Command, Outcome } from "../../generated";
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

import { expect, test } from "nsh/test";
import type { ModelStatsDto } from "../generated";
import { expectDaemonFailure, exchange, openedClient } from "./fake-client";
import { getModelStats } from "./stats";

const STATS: ModelStatsDto = {
  rows: [],
  hints: [],
  unattributed: 0,
};

const PROJECT = "11111111-1111-4111-8111-111111111111";

test("getModelStats sends the window and returns the stats", async () => {
  await expectStats(
    { window: "last30_days" },
    { type: "get_model_stats", window: "last30_days" },
  );
});

test("getModelStats includes project when asked for one project", async () => {
  await expectStats(
    { project: PROJECT, window: "last7_days" },
    { type: "get_model_stats", project: PROJECT, window: "last7_days" },
  );
});

test("getModelStats surfaces daemon failure messages", async () => {
  const { client, socket } = await openedClient();
  await expectDaemonFailure(
    socket,
    getModelStats(client, { window: "all" }),
    "stats store unavailable",
  );
  client.dispose();
});

async function expectStats(
  query: Parameters<typeof getModelStats>[1],
  expected: unknown,
): Promise<void> {
  const { client, socket } = await openedClient();
  const pending = getModelStats(client, query);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "model_stats", stats: STATS },
  });
  expect(command).toEqual(expected);
  await expect(pending).resolves.toEqual(STATS);
  client.dispose();
}

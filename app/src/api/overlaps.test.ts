import { expect, test } from "nsh/test";
import type { Event, Overlap } from "../generated";
import { SAMPLE_AGENTS } from "../features/workspace/sample-agents";
import { exchange, openedClient, wait } from "./fake-client";
import type { FakeWebSocket } from "./fake-socket";
import { getOverlaps, onOverlapsChanged } from "./overlaps";

const PROJECT = SAMPLE_AGENTS[0]!.project_id;
const TASK_A = "11111111-1111-4111-8111-111111111101";
const TASK_B = "11111111-1111-4111-8111-111111111102";

const SAMPLE_OVERLAP: Overlap = {
  task_a: TASK_A,
  task_b: TASK_B,
  paths: ["crates/orders/**"],
};

test("getOverlaps sends get_overlaps and returns pairs", async () => {
  const { client, socket } = await openedClient();
  const pending = getOverlaps(client, PROJECT);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "overlaps", overlaps: [SAMPLE_OVERLAP] },
  });
  expect(command).toEqual({ type: "get_overlaps", project_id: PROJECT });
  await expect(pending).resolves.toEqual([SAMPLE_OVERLAP]);
  client.dispose();
});

test("onOverlapsChanged forwards the project id", async () => {
  const seen = await collectOverlapEvents({
    type: "overlaps_changed",
    project_id: PROJECT,
  });
  expect(seen).toEqual([PROJECT]);
});

test("onOverlapsChanged ignores other events", async () => {
  const seen = await collectOverlapEvents({
    type: "storage_changed",
    project_id: PROJECT,
  });
  expect(seen).toEqual([]);
});

async function collectOverlapEvents(event: Event): Promise<string[]> {
  const { client, socket } = await openedClient();
  const seen: string[] = [];
  const off = onOverlapsChanged(client, (projectId) => seen.push(projectId));
  pushEvent(socket, event);
  await wait(20);
  off();
  client.dispose();
  return seen;
}

function pushEvent(socket: FakeWebSocket, event: Event): void {
  socket.simulateMessage(JSON.stringify({ type: "event", event }));
}

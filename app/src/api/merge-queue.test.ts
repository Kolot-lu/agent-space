import { expect, test } from "nsh/test";
import type { Event, MergeEntryDto } from "../generated";
import { SAMPLE_AGENTS } from "../features/workspace/sample-agents";
import { exchange, openedClient, wait } from "./fake-client";
import {
  cancelMerge,
  getMergeQueue,
  onMergeQueueChanged,
  retryMerge,
  setMergeChecks,
} from "./merge-queue";

const PROJECT = SAMPLE_AGENTS[0]!.project_id;
const TASK = "11111111-1111-4111-8111-111111111101";
const ENTRY: MergeEntryDto = {
  id: "11111111-1111-4111-8111-111111111201",
  project: PROJECT,
  task: TASK,
  repo: "11111111-1111-4111-8111-111111111301",
  repo_name: "app",
  branch: "kas/p/w",
  target: "main",
  step: { type: "queued" },
  attempts: 0,
  queued_at: 1,
  updated_at: 1,
};

test("getMergeQueue sends get_merge_queue and returns entries", async () => {
  const { client, socket } = await openedClient();
  const pending = getMergeQueue(client, PROJECT);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "merge_queue", entries: [ENTRY] },
  });
  expect(command).toEqual({ type: "get_merge_queue", project: PROJECT });
  await expect(pending).resolves.toEqual([ENTRY]);
  client.dispose();
});

test("cancelMerge retryMerge and setMergeChecks send the matching commands", async () => {
  const { client, socket } = await openedClient();
  const cancel = cancelMerge(client, TASK);
  expect(await exchange(socket, cancel, { status: "success", output: { type: "done" } })).toEqual({
    type: "cancel_merge",
    task: TASK,
  });
  const retry = retryMerge(client, ENTRY.id);
  expect(
    await exchange(socket, retry, {
      status: "success",
      output: { type: "merge_entry", entry: ENTRY },
    }),
  ).toEqual({ type: "retry_merge", entry: ENTRY.id });
  const set = setMergeChecks(client, PROJECT, ENTRY.repo, [
    { name: "fmt", argv: ["true"] },
  ]);
  expect(
    await exchange(socket, set, {
      status: "success",
      output: {
        type: "repo",
        repo: {
          id: ENTRY.repo,
          name: "app",
          path: "/tmp/app",
          default_branch: "main",
          merge_checks: [{ name: "fmt", argv: ["true"] }],
        },
      },
    }),
  ).toEqual({
    type: "set_merge_checks",
    project: PROJECT,
    repo: ENTRY.repo,
    checks: [{ name: "fmt", argv: ["true"] }],
  });
  client.dispose();
});

test("onMergeQueueChanged forwards the entry", async () => {
  const opened = await openedClient();
  const ids: string[] = [];
  const stop = onMergeQueueChanged(opened.client, (_project, entry) => ids.push(entry.id));
  const event: Event = { type: "merge_queue_changed", project: PROJECT, entry: ENTRY };
  opened.socket.simulateMessage(JSON.stringify({ type: "event", event }));
  await wait(20);
  stop();
  opened.client.dispose();
  expect(ids).toEqual([ENTRY.id]);
});

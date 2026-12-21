import { expect, test } from "nsh/test";
import type {
  Checkpoint,
  FileChange,
  RollbackOutcome,
  TaskCheckpoints,
} from "../generated";
import { SAMPLE_AGENTS } from "../features/workspace/sample-agents";
import { exchange, openedClient } from "./fake-client";
import {
  checkpointDiff,
  createCheckpoint,
  listCheckpoints,
  rollbackCheckpoint,
} from "./checkpoints";

const TASK_ID = "11111111-1111-4111-8111-111111111301";

const SAMPLE_CHECKPOINT: Checkpoint = {
  number: 2,
  label: "After handlers",
  created_at: 1_700_000_000,
  commit: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  head: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
  files: 3,
  added: 40,
  removed: 2,
};

const SAMPLE_LIST: TaskCheckpoints = {
  task: TASK_ID,
  agent: SAMPLE_AGENTS[0]!.id,
  target: {
    type: "worktrees",
    repos: [
      {
        repo: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
        repo_name: "shop-api",
        list: { items: [SAMPLE_CHECKPOINT], current: 2 },
      },
    ],
  },
};

test("listCheckpoints sends list_checkpoints", async () => {
  const { client, socket } = await openedClient();
  const pending = listCheckpoints(client, TASK_ID);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "task_checkpoints", checkpoints: SAMPLE_LIST },
  });
  expect(command).toEqual({ type: "list_checkpoints", task: TASK_ID });
  await expect(pending).resolves.toEqual(SAMPLE_LIST);
  client.dispose();
});

test("createCheckpoint sends create_checkpoint with label", async () => {
  const { client, socket } = await openedClient();
  const pending = createCheckpoint(client, TASK_ID, "Manual checkpoint");
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "checkpoint", checkpoint: SAMPLE_CHECKPOINT },
  });
  expect(command).toEqual({
    type: "create_checkpoint",
    task: TASK_ID,
    label: "Manual checkpoint",
  });
  await expect(pending).resolves.toEqual(SAMPLE_CHECKPOINT);
  client.dispose();
});

test("checkpointDiff sends checkpoint_diff", async () => {
  const { client, socket } = await openedClient();
  const files: FileChange[] = [
    { path: "app/src/api/tasks.ts", added: 10, removed: 1, binary: false },
  ];
  const pending = checkpointDiff(client, TASK_ID, 2);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "file_changes", files },
  });
  expect(command).toEqual({
    type: "checkpoint_diff",
    task: TASK_ID,
    number: 2,
  });
  await expect(pending).resolves.toEqual(files);
  client.dispose();
});

test("rollbackCheckpoint sends rollback_checkpoint", async () => {
  const { client, socket } = await openedClient();
  const outcome: RollbackOutcome = {
    backup: { ...SAMPLE_CHECKPOINT, number: 3, label: "Backup before rolling back" },
    paused_agent: true,
  };
  const pending = rollbackCheckpoint(client, TASK_ID, 2);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "rollback_outcome", outcome },
  });
  expect(command).toEqual({
    type: "rollback_checkpoint",
    task: TASK_ID,
    number: 2,
  });
  await expect(pending).resolves.toEqual(outcome);
  client.dispose();
});

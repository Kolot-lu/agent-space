import { expect, test } from "nsh/test";
import type {
  ApproveOutcome,
  BranchReview,
  Task,
  TaskReview,
} from "../generated";
import { SAMPLE_AGENTS } from "../features/workspace/sample-agents";
import { exchange, openedClient } from "./fake-client";
import {
  approveTask,
  getTaskReview,
  listTasks,
  sendBackTask,
} from "./tasks";

const PROJECT = SAMPLE_AGENTS[0]!.project_id;
const TASK_ID = "11111111-1111-4111-8111-111111111101";

const SAMPLE_TASK: Task = {
  id: TASK_ID,
  project_id: PROJECT,
  title: "Orders search",
  spec: {
    description: "Add search",
    steps: [],
    files: [],
    acceptance: [],
  },
  role: "backend",
  status: { type: "review" },
  depends_on: [],
  active_ms: 0,
};

const BRANCH: BranchReview = {
  branch: "kas/shop/backend",
  target: "main",
  commits_ahead: 2,
  files: [
    {
      path: "crates/search.rs",
      added: 10,
      removed: 2,
      binary: false,
    },
  ],
  uncommitted_files: 0,
  conflicts: [],
};

const SAMPLE_REVIEW: TaskReview = {
  task: SAMPLE_TASK,
  agent: SAMPLE_AGENTS[0]!.id,
  target: {
    type: "worktrees",
    repos: [
      {
        repo: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
        repo_name: "shop-api",
        review: BRANCH,
      },
    ],
  },
};

test("listTasks sends list_tasks and returns tasks", async () => {
  const { client, socket } = await openedClient();
  const pending = listTasks(client, PROJECT);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "tasks", tasks: [SAMPLE_TASK] },
  });
  expect(command).toEqual({ type: "list_tasks", project: PROJECT });
  await expect(pending).resolves.toEqual([SAMPLE_TASK]);
  client.dispose();
});

test("getTaskReview sends get_task_review", async () => {
  const { client, socket } = await openedClient();
  const pending = getTaskReview(client, TASK_ID);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "task_review", review: SAMPLE_REVIEW },
  });
  expect(command).toEqual({ type: "get_task_review", task: TASK_ID });
  await expect(pending).resolves.toEqual(SAMPLE_REVIEW);
  client.dispose();
});

test("approveTask sends approve_task", async () => {
  const { client, socket } = await openedClient();
  const outcome: ApproveOutcome = {
    type: "done",
    merges: [
      {
        repo: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
        repo_name: "shop-api",
        commit: "abcdef0123456789",
      },
    ],
  };
  const pending = approveTask(client, TASK_ID);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "approve_outcome", outcome },
  });
  expect(command).toEqual({ type: "approve_task", task: TASK_ID });
  await expect(pending).resolves.toEqual(outcome);
  client.dispose();
});

test("sendBackTask sends send_back_task with comment", async () => {
  const { client, socket } = await openedClient();
  const returned: Task = {
    ...SAMPLE_TASK,
    status: { type: "in_progress" },
  };
  const pending = sendBackTask(client, TASK_ID, "Fix the edge case");
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "task", task: returned },
  });
  expect(command).toEqual({
    type: "send_back_task",
    task: TASK_ID,
    comment: "Fix the edge case",
  });
  await expect(pending).resolves.toEqual(returned);
  client.dispose();
});

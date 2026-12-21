import { expect, test } from "nsh/test";
import type { ModelChoice, ReviewerPolicyDto, TaskReviewRecordDto } from "../generated";
import { expectDaemonFailure, exchange, openedClient } from "./fake-client";
import {
  getReviewerPolicy,
  listTaskReviews,
  setReviewerPolicy,
} from "./reviewer";

const PROJECT = "11111111-1111-4111-8111-111111111111";
const TASK = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa1";
const CHOICE: ModelChoice = { provider: "codex", model: "gpt-5" };

const POLICY: ReviewerPolicyDto = { enabled: true };

const RECORD: TaskReviewRecordDto = {
  id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbb1",
  project: PROJECT,
  task: TASK,
  author: "cccccccc-cccc-4ccc-8ccc-ccccccccccc1",
  state: { kind: "pending" },
  findings: [],
  requested_at: 1,
};

test("getReviewerPolicy sends the project and returns the policy", async () => {
  const { client, socket } = await openedClient();
  const pending = getReviewerPolicy(client, PROJECT);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "reviewer_policy", policy: POLICY },
  });
  expect(command).toEqual({ type: "get_reviewer_policy", project: PROJECT });
  await expect(pending).resolves.toEqual(POLICY);
  client.dispose();
});

test("setReviewerPolicy omits choice when suggestion is used", async () => {
  await expectSet({ enabled: true });
});

test("setReviewerPolicy sends the picked model", async () => {
  await expectSet({ enabled: true, choice: CHOICE }, CHOICE);
});

async function expectSet(
  expected: {
    readonly enabled: boolean;
    readonly choice?: ModelChoice;
  },
  choice?: ModelChoice,
): Promise<void> {
  const { client, socket } = await openedClient();
  const pending = setReviewerPolicy(client, PROJECT, expected.enabled, choice);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "done" },
  });
  expect(command).toEqual({
    type: "set_reviewer_policy",
    project: PROJECT,
    ...expected,
  });
  await pending;
  client.dispose();
}

test("listTaskReviews sends project and task and returns records", async () => {
  const { client, socket } = await openedClient();
  const pending = listTaskReviews(client, PROJECT, TASK);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "task_reviews", reviews: [RECORD] },
  });
  expect(command).toEqual({
    type: "list_task_reviews",
    project: PROJECT,
    task: TASK,
  });
  await expect(pending).resolves.toEqual([RECORD]);
  client.dispose();
});

test("reviewer commands surface daemon failure messages", async () => {
  const { client, socket } = await openedClient();
  const pending = getReviewerPolicy(client, PROJECT);
  await expectDaemonFailure(socket, pending, "reviewer unavailable");
  client.dispose();
});

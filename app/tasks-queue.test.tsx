import { expect, open, test } from "nsh/test";
import {
  QUEUE_ENTRY_BLOCKED,
  QUEUE_ENTRY_CHECKING,
  QUEUE_ENTRY_MERGED,
  QUEUE_ENTRY_QUEUED,
  QUEUE_ENTRY_SENT,
  QUEUE_MERGED_LABEL,
  QUEUE_REPO_BACKEND,
  QUEUE_REPO_DOCS,
  QUEUE_REPO_FRONTEND,
} from "./tests/tasks-queue-sample";
import {
  REVIEW_TASK_CLEAN,
  REVIEW_TASK_INPLACE,
} from "./tests/tasks-review-sample";

async function openQueue(file: string) {
  const app = await open(file, {
    platform: "macos",
    width: 1280,
    height: 800,
  });
  await app.waitFor("id:top-bar");
  await app.waitFor("id:workspace-nav-tasks");
  await app.press("id:workspace-nav-tasks");
  await app.waitFor("id:tasks-view-queue");
  await app.press("id:tasks-view-queue");
  await app.waitFor("id:tasks-queue");
  return app;
}

test("populated queue lists repos, steps, and actions", async () => {
  const app = await openQueue("./tests/test-tasks-queue-populated.tsx");
  await app.waitFor(`id:tasks-queue-row-${QUEUE_ENTRY_CHECKING}`);
  const text = app.texts().join("\n");
  expect(text).toContain("update onto the current target");
  expect(text).not.toContain("rebase");
  expect(text).not.toContain("squash-merge");
  expect(text).toContain("Running checks 2/3");
  expect(text).toContain("Queued #2");
  expect(text).toContain("Sent back");
  expect(text).toContain("conflicts in crates/orders/src/api/create.rs");
  expect(text).toContain(QUEUE_MERGED_LABEL);
  expect(text).toContain("Blocked");
  expect(text).toContain("check fmt failed");
  expect(text).toContain("Review panel clean");
  expect(text).not.toContain("11111111");
  expect(text).toContain("Waits for review");
  expect(text).toContain("In-place approve");
  expect(text).toContain("touches crates/catalog/src/search.rs");
  expect(app.shows(`id:tasks-queue-repo-${QUEUE_REPO_BACKEND}`)).toBe(true);
  expect(app.shows(`id:tasks-queue-repo-${QUEUE_REPO_FRONTEND}`)).toBe(true);
  expect(app.shows(`id:tasks-queue-retry-${QUEUE_ENTRY_BLOCKED}`)).toBe(true);
  expect(app.shows(`id:tasks-queue-cancel-${QUEUE_ENTRY_QUEUED}`)).toBe(true);
  expect(app.shows(`id:tasks-queue-cancel-${QUEUE_ENTRY_SENT}`)).toBe(false);
  expect(app.shows(`id:tasks-queue-retry-${QUEUE_ENTRY_SENT}`)).toBe(false);
  expect(app.shows(`id:tasks-queue-status-${QUEUE_ENTRY_MERGED}`)).toBe(true);
  expect(app.shows(`id:tasks-queue-wait-${REVIEW_TASK_INPLACE}`)).toBe(true);
  expect(app.shows(`id:tasks-queue-overlap-${QUEUE_ENTRY_CHECKING}`)).toBe(true);
});

test("queue row opens the shared task detail panel", async () => {
  const app = await openQueue("./tests/test-tasks-queue-populated.tsx");
  await app.waitFor(`id:tasks-queue-open-${QUEUE_ENTRY_CHECKING}`);
  await app.press(`id:tasks-queue-open-${QUEUE_ENTRY_CHECKING}`);
  await app.waitFor("id:task-detail");
  expect(app.texts().join("\n")).toContain("Review panel clean");
  await app.press("id:task-detail-close");
  await app.waitUntil(() => !app.shows("id:task-detail"));
});

test("empty queue shows the empty state", async () => {
  const app = await openQueue("./tests/test-tasks-queue-empty.tsx");
  await app.waitFor("id:tasks-queue-empty");
  expect(app.texts().join("\n")).toContain("Merge queue is empty");
});

test("repo without merge checks explains direct approve", async () => {
  const app = await openQueue("./tests/test-tasks-queue-no-checks.tsx");
  await app.waitFor(`id:tasks-queue-no-checks-${QUEUE_REPO_DOCS}`);
  const text = app.texts().join("\n");
  expect(text).toContain("Approve merges directly into the target branch");
  expect(app.shows(`id:tasks-queue-repositories-${QUEUE_REPO_DOCS}`)).toBe(true);
  expect(text).not.toContain("Set merge checks");
  expect(app.shows("id:tasks-queue-checks-editor")).toBe(false);
});

test("failed check offers show output, retry, and cancel", async () => {
  const app = await openQueue("./tests/test-tasks-queue-failed.tsx");
  await app.waitFor(`id:tasks-queue-output-${QUEUE_ENTRY_BLOCKED}`);
  expect(app.texts().join("\n")).toContain("Blocked");
  await app.press(`id:tasks-queue-output-${QUEUE_ENTRY_BLOCKED}`);
  await app.waitFor(`id:tasks-queue-log-${QUEUE_ENTRY_BLOCKED}`);
  expect(app.texts().join("\n")).toContain("error: fmt failed");
  await app.press(`id:tasks-queue-retry-${QUEUE_ENTRY_BLOCKED}`);
  await app.waitUntil(() => app.texts().join("\n").includes("Queued #1"));
  await app.press(`id:tasks-queue-cancel-${QUEUE_ENTRY_BLOCKED}`);
  await app.waitUntil(
    () => !app.shows(`id:tasks-queue-row-${QUEUE_ENTRY_BLOCKED}`),
  );
});

test("cancel removes an active queue entry", async () => {
  const app = await openQueue("./tests/test-tasks-queue-populated.tsx");
  await app.waitFor(`id:tasks-queue-cancel-${QUEUE_ENTRY_QUEUED}`);
  await app.press(`id:tasks-queue-cancel-${QUEUE_ENTRY_QUEUED}`);
  await app.waitUntil(
    () => !app.shows(`id:tasks-queue-row-${QUEUE_ENTRY_QUEUED}`),
  );
});

test("live merge_queue_changed updates the row", async () => {
  const app = await openQueue("./tests/test-tasks-queue-live.tsx");
  await app.waitFor("id:tasks-queue");
  expect(app.texts().join("\n")).toContain("Updating");
  expect(app.texts().join("\n")).toContain("Merging");
  await app.press("id:tasks-queue-sim-live");
  await app.waitUntil(() =>
    app.texts().join("\n").includes("Running checks 1/3"),
  );
});

test("board remains the default tasks view", async () => {
  const app = await open("./tests/test-tasks-queue-populated.tsx", {
    platform: "macos",
    width: 1280,
    height: 800,
  });
  await app.waitFor("id:workspace-nav-tasks");
  await app.press("id:workspace-nav-tasks");
  await app.waitFor("id:tasks-board");
  expect(app.shows("id:tasks-view-board")).toBe(true);
});

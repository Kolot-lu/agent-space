import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";
import {
  REVIEW_TASK_CHECKPOINTS,
  REVIEW_TASK_CP_DONE,
  REVIEW_TASK_CP_EMPTY,
  REVIEW_TASK_CP_NONE,
  REVIEW_TASK_INPLACE,
} from "./tests/tasks-review-sample";

async function openTasksBoard(file: string) {
  const app = await openHarness(file, { width: 1280, height: 800 });
  await app.waitFor("id:top-bar");
  await app.waitFor("id:workspace-nav-tasks");
  await app.press("id:workspace-nav-tasks");
  await app.waitFor("id:tasks-board");
  return app;
}

async function openCheckpointsTab(
  app: Awaited<ReturnType<typeof openTasksBoard>>,
  taskId: string,
): Promise<void> {
  await app.press(`id:task-card-${taskId}`, { position: { x: 24, y: 12 } });
  await app.waitFor("id:task-detail");
  await app.press("text:Checkpoints");
  await app.waitFor("id:task-detail-checkpoints");
}

test("checkpoints list shows current chip, stats and times", async () => {
  const app = await openTasksBoard("./tests/test-tasks-checkpoints.tsx");
  await openCheckpointsTab(app, REVIEW_TASK_CHECKPOINTS);
  await app.waitFor("id:checkpoints-timeline");
  expect(app.shows("id:checkpoint-current-4")).toBe(true);
  expect(screenTexts(app)).toContain("After step 3 · validation");
  expect(screenTexts(app)).toContain("2 files · +64 −9");
  expect(screenTexts(app)).toContain("No changes");
  expect(screenTexts(app).some((t) => /^\d{2}:\d{2}$/.test(t))).toBe(true);
  expect(app.shows("id:checkpoint-rollback-4")).toBe(false);
  expect(app.shows("id:checkpoint-rollback-3")).toBe(true);
});

test("diff toggle loads the shared files panel", async () => {
  const app = await openTasksBoard("./tests/test-tasks-checkpoints.tsx");
  await openCheckpointsTab(app, REVIEW_TASK_CHECKPOINTS);
  await app.waitFor("id:checkpoint-diff-3");
  await app.press("id:checkpoint-diff-3");
  await app.waitFor("id:checkpoint-files-3");
  expect(screenTexts(app)).toContain("2 files changed");
  expect(screenTexts(app)).toContain("crates/orders/src/validate.rs");
  await app.press("id:checkpoint-diff-3");
  await app.waitUntil(() => !app.shows("id:checkpoint-files-3"));
});

test("rollback confirm calls daemon and shows paused banner", async () => {
  const app = await openTasksBoard("./tests/test-tasks-checkpoints.tsx");
  await openCheckpointsTab(app, REVIEW_TASK_CHECKPOINTS);
  await app.press("id:checkpoint-rollback-3");
  await app.waitFor("id:checkpoint-confirm-3");
  expect(
    screenTexts(app).some((t) =>
      t.includes('Roll back to “After step 2 · handlers”?'),
    ),
  ).toBe(true);
  await app.press("id:checkpoint-confirm-go-3");
  await app.waitFor("id:checkpoints-rollback-result");
  expect(
    screenTexts(app).some((t) => t.includes("Rolled back. Backup saved as")),
  ).toBe(true);
  await app.waitFor("id:checkpoints-paused-note");
  expect(screenTexts(app)).toContain(
    "backend is paused — resume it when ready.",
  );
});

test("rollback without pause omits paused line", async () => {
  const app = await openTasksBoard(
    "./tests/test-tasks-checkpoints-no-pause.tsx",
  );
  await openCheckpointsTab(app, REVIEW_TASK_CHECKPOINTS);
  await app.press("id:checkpoint-rollback-3");
  await app.waitFor("id:checkpoint-confirm-3");
  await app.press("id:checkpoint-confirm-go-3");
  await app.waitFor("id:checkpoints-rollback-result");
  expect(app.shows("id:checkpoints-paused-note")).toBe(false);
});

test("Done task hides rollback buttons", async () => {
  const app = await openTasksBoard("./tests/test-tasks-checkpoints-done.tsx");
  await openCheckpointsTab(app, REVIEW_TASK_CP_DONE);
  await app.waitFor("id:checkpoints-timeline");
  expect(app.shows("id:checkpoint-rollback-3")).toBe(false);
  expect(app.shows("id:checkpoint-rollback-1")).toBe(false);
});

test("save checkpoint validates length and creates", async () => {
  const app = await openTasksBoard("./tests/test-tasks-checkpoints.tsx");
  await openCheckpointsTab(app, REVIEW_TASK_CHECKPOINTS);
  await app.waitFor("id:checkpoints-label-input");
  await app.clear("id:checkpoints-label-input");
  await app.type("id:checkpoints-label-input", "x".repeat(201));
  await app.waitFor("id:checkpoints-label-error");
  expect(screenTexts(app)).toContain(
    "Label must be at most 200 characters.",
  );
  await app.clear("id:checkpoints-label-input");
  await app.type("id:checkpoints-label-input", "Manual save");
  await app.waitUntil(() => !app.shows("id:checkpoints-label-error"));
  await app.press("id:checkpoints-save-button");
  await app.waitUntil(() => screenTexts(app).includes("Manual save"));
});test("empty worktree list shows hint", async () => {
  const app = await openTasksBoard("./tests/test-tasks-checkpoints-empty.tsx");
  await openCheckpointsTab(app, REVIEW_TASK_CP_EMPTY);
  await app.waitFor("id:checkpoints-empty");
  expect(screenTexts(app)).toContain(
    "No checkpoints yet. One is saved when work starts, when the task is sent for review and when it is sent back.",
  );
});

test("in-place and no-assignee show unavailable copy", async () => {
  const inplace = await openTasksBoard(
    "./tests/test-tasks-checkpoints-inplace.tsx",
  );
  await openCheckpointsTab(inplace, REVIEW_TASK_INPLACE);
  await inplace.waitFor("id:checkpoints-unavailable");
  expect(screenTexts(inplace)).toContain(
    "Checkpoints need an agent working in its own worktree.",
  );

  const none = await openTasksBoard("./tests/test-tasks-checkpoints-none.tsx");
  await openCheckpointsTab(none, REVIEW_TASK_CP_NONE);
  await none.waitFor("id:checkpoints-unavailable");
});

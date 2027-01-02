import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";
import {
  REVIEW_TASK_CLEAN,
  REVIEW_TASK_CONFLICTS,
  REVIEW_TASK_EMPTY,
  REVIEW_TASK_INPLACE,
  REVIEW_TASK_TODO,
} from "./tests/tasks-review-sample";

async function openTasksBoard(file: string) {
  const app = await openHarness(file, { width: 1280, height: 800 });
  await app.waitFor("id:top-bar");
  await app.waitFor("id:workspace-nav-tasks");
  await app.press("id:workspace-nav-tasks");
  await app.waitFor("id:tasks-board");
  return app;
}

async function pressTaskCard(
  app: Awaited<ReturnType<typeof openTasksBoard>>,
  taskId: string,
): Promise<void> {
  await app.press(`id:task-card-${taskId}`, { position: { x: 24, y: 12 } });
}

test("selecting a card opens Spec detail; Esc closes", async () => {
  const app = await openTasksBoard("./tests/test-tasks-review-board.tsx");
  await pressTaskCard(app, REVIEW_TASK_TODO);
  await app.waitFor("id:task-detail");
  await app.waitFor("id:task-detail-spec");
  expect(screenTexts(app)).toContain("Ship the review panel for task detail.");
  expect(screenTexts(app)).toContain("1. Wire API");
  await app.press("id:task-detail-close");
  await app.waitUntil(() => !app.shows("id:task-detail"));
});

test("tabs switch Spec, Report and Review", async () => {
  const app = await openTasksBoard("./tests/test-tasks-review-board.tsx");
  await pressTaskCard(app, REVIEW_TASK_CLEAN);
  await app.waitFor("id:task-detail");
  await app.waitFor("id:task-detail-review");
  expect(app.shows("id:review-worktree")).toBe(true);
  await app.press("text:Spec");
  await app.waitFor("id:task-detail-spec");
  await app.press("text:Report");
  await app.waitFor("id:task-detail-report");
  expect(screenTexts(app)).toContain("Files listed; ready to merge.");
});

test("review clean shows files and approve refreshes to Done", async () => {
  const app = await openTasksBoard("./tests/test-tasks-review-clean.tsx");
  await pressTaskCard(app, REVIEW_TASK_CLEAN);
  await app.waitFor("id:review-files-panel");
  expect(screenTexts(app)).toContain("No conflicts");
  expect(screenTexts(app)).toContain("3 files changed");
  expect(screenTexts(app)).toContain(
    "1 uncommitted file — committed on approve",
  );
  expect(app.shows("id:review-file-binary")).toBe(true);
  expect(app.accessibility("id:task-detail-status-glyph")?.label).toBe(
    "status-glyph:eye",
  );
  await app.press("id:review-approve");
  await app.waitFor("id:review-outcome-done");
  expect(screenTexts(app).some((t) => t.includes("Merged into main"))).toBe(
    true,
  );
  await app.waitFor("id:review-nothing-to-merge");
  expect(app.shows("id:review-uncommitted")).toBe(false);
  await app.waitUntil(
    () => app.accessibility("id:task-detail-status")?.label === "Done",
  );
  await app.waitUntil(
    () =>
      app.accessibility("id:task-detail-status-glyph")?.label ===
      "status-glyph:check-circle",
  );
});

test("review conflicts lists paths and disables approve", async () => {
  const app = await openTasksBoard("./tests/test-tasks-review-conflicts.tsx");
  await pressTaskCard(app, REVIEW_TASK_CONFLICTS);
  await app.waitFor("id:review-conflicts-some");
  expect(screenTexts(app)).toContain("Conflicts in 1 file");
  await app.waitFor("id:review-conflicts-list");
  expect(screenTexts(app)).toContain("app/src/api/tasks.ts");
  expect(app.shows("id:review-file-conflict")).toBe(true);
  expect(app.shows("id:review-approve-reason")).toBe(true);
});

test("nothing-to-merge state", async () => {
  const app = await openTasksBoard("./tests/test-tasks-review-empty.tsx");
  await pressTaskCard(app, REVIEW_TASK_EMPTY);
  await app.waitFor("id:review-nothing-to-merge");
  expect(screenTexts(app)).toContain(
    "Nothing to merge — everything on this branch is already in main.",
  );
});

test("in-place review shows mark-done copy", async () => {
  const app = await openTasksBoard("./tests/test-tasks-review-inplace.tsx");
  await pressTaskCard(app, REVIEW_TASK_INPLACE);
  await app.waitFor("id:review-inplace");
  expect(screenTexts(app)).toContain(
    "Nothing to merge: this agent has no branch of its own. Approving only marks the task done.",
  );
  await app.press("id:review-approve");
  await app.waitFor("id:review-outcome-done");
  expect(screenTexts(app)).toContain("Approved.");
});

test("send back validates empty and sends comment", async () => {
  const app = await openTasksBoard("./tests/test-tasks-review-clean.tsx");
  await pressTaskCard(app, REVIEW_TASK_CLEAN);
  await app.waitFor("id:review-send-back-input");
  expect(app.shows("id:review-send-back-button")).toBe(true);
  await app.type("id:review-send-back-input", "Please add tests");
  await app.press("id:review-send-back-button");
  await app.waitFor("id:review-waiting");
  await app.waitUntil(
    () => app.accessibility("id:task-detail-status")?.label === "In progress",
  );
});

test("queued review hides Approve and keeps Send back", async () => {
  const app = await openTasksBoard("./tests/test-tasks-review-merge-queued.tsx");
  await pressTaskCard(app, REVIEW_TASK_CLEAN);
  await app.waitFor("id:review-merge-queue-queued");
  expect(app.shows("id:review-approve")).toBe(false);
  expect(app.shows("id:review-send-back-button")).toBe(true);
  expect(app.shows("id:review-merge-cancel")).toBe(true);
});

test("send back while queued only sends send_back_task", async () => {
  const app = await openTasksBoard("./tests/test-tasks-review-merge-queued.tsx");
  await pressTaskCard(app, REVIEW_TASK_CLEAN);
  await app.waitFor("id:review-send-back-input");
  await app.type("id:review-send-back-input", "Please add tests");
  await app.press("id:review-send-back-button");
  await app.waitUntil(
    () => app.accessibility("id:task-detail-status")?.label === "In progress",
  );
  expect(app.texts().join("\n")).toContain("send_back_task");
  expect(app.texts().join("\n")).not.toContain("cancel_merge");
});

test("queued approve result stays in review", async () => {
  const app = await openTasksBoard("./tests/test-tasks-review-queued.tsx");
  await pressTaskCard(app, REVIEW_TASK_CLEAN);
  await app.waitFor("id:review-approve");
  await app.press("id:review-approve");
  await app.waitFor("id:review-outcome-queued");
  expect(screenTexts(app)).toContain("Queued for merge (#2)");
  await app.waitUntil(
    () => app.accessibility("id:task-detail-status")?.label === "Review",
  );
});

test("target-dirty approve result shows warning", async () => {
  const app = await openTasksBoard("./tests/test-tasks-review-dirty.tsx");
  await pressTaskCard(app, REVIEW_TASK_CLEAN);
  await app.waitFor("id:review-approve");
  await app.press("id:review-approve");
  await app.waitFor("id:review-outcome-dirty");
  expect(
    screenTexts(app).some((t) =>
      t.includes("checkout has uncommitted changes"),
    ),
  ).toBe(true);
});

test("approve conflicts outcome lists files to resolve", async () => {
  const app = await openTasksBoard(
    "./tests/test-tasks-review-approve-conflicts.tsx",
  );
  await pressTaskCard(app, REVIEW_TASK_CLEAN);
  await app.waitFor("id:review-approve");
  await app.press("id:review-approve");
  await app.waitFor("id:review-outcome-conflicts");
  expect(screenTexts(app)).toContain(
    "Conflicts — send it back to the agent to resolve.",
  );
  expect(screenTexts(app)).toContain("app/src/api/tasks.ts");
});

test("task-changed event refetches the review snapshot", async () => {
  const app = await openTasksBoard("./tests/test-tasks-review-clean.tsx");
  await pressTaskCard(app, REVIEW_TASK_CLEAN);
  await app.waitFor("id:review-files-panel");
  expect(screenTexts(app)).toContain("3 files changed");
  await app.press("id:tasks-review-sim-update");
  await app.waitUntil(() => screenTexts(app).includes("4 files changed"));
  expect(screenTexts(app)).toContain("app/src/features/tasks/plural.ts");
  expect(app.shows("id:review-uncommitted")).toBe(false);
});

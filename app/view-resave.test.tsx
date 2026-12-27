import { expect, test } from "nsh/test";
import type { App } from "nsh/test";
import { openHarness, screenTexts } from "./harness";
import { REVIEW_TASK_CLEAN } from "./tests/tasks-review-sample";

const pause = () => new Promise((resolve) => setTimeout(resolve, 300));

async function openViews(): Promise<App> {
  const app = await openHarness("./tests/test-view-resave.tsx", { width: 1400, height: 900 });
  await app.waitFor("id:tasks-screen");
  await pause();
  return app;
}

/** How often each command was sent. */
function reads(app: App): Record<string, number> {
  const line = screenTexts(app).find((t) => t.startsWith("reads ")) ?? "";
  return Object.fromEntries(
    line
      .slice("reads ".length)
      .split(" ")
      .map((pair) => pair.split("="))
      .map(([command, count]) => [command, Number(count)]),
  );
}

/**
 * Saves the task and the project twice with the open view and expects `commands`, which the
 * view reads when it opens, not to be read again.
 */
async function expectNoNewReads(app: App, commands: readonly string[]): Promise<void> {
  await pause();
  const before = reads(app);
  for (const command of commands) {
    expect(before[command] ?? 0).toBeGreaterThan(0);
  }
  await app.press("id:harness-resave");
  await app.press("id:harness-resave");
  await pause();
  expect(reads(app)).toEqual(before);
}

async function openTask(tab: string): Promise<App> {
  const app = await openViews();
  await app.press(`id:task-card-${REVIEW_TASK_CLEAN}`, { position: { x: 24, y: 12 } });
  await app.waitFor("id:task-detail");
  await app.press(`text:${tab}`);
  return app;
}

async function openView(view: string): Promise<App> {
  const app = await openViews();
  await app.press(`id:harness-view-${view}`);
  return app;
}

test("saving the project keeps the board's links, queue and plan", async () => {
  const app = await openViews();
  await expectNoNewReads(app, ["get_forge", "get_merge_queue", "get_plan_overview"]);
});

test("saving the project keeps the chosen task filter", async () => {
  const app = await openViews();
  const other = "text:Task of another role";
  expect(app.shows(other)).toBe(true);
  await app.press("id:tasks-filter-role");
  await app.waitFor("id:tasks-filter-role-option-backend");
  await app.press("id:tasks-filter-role-option-backend");
  await app.waitUntil(() => !app.shows(other));
  await app.press("id:harness-resave");
  await pause();
  expect(app.shows(other)).toBe(false);
});

test("saving the project does not load the merge queue again", async () => {
  const app = await openViews();
  await app.press("text:Merge queue");
  await app.waitFor("id:tasks-queue");
  await expectNoNewReads(app, ["list_projects", "get_merge_queue"]);
});

test("saving the task keeps the review tab's blocks", async () => {
  const app = await openTask("Review");
  await expectNoNewReads(app, ["get_reviewer_policy", "list_task_reviews", "get_forge"]);
});

test("saving the task does not read the timeline's questions again", async () => {
  const app = await openTask("Timeline");
  await expectNoNewReads(app, ["list_questions", "list_messages"]);
});

test("saving the task keeps the context and checkpoints", async () => {
  const app = await openTask("Context at start");
  await expectNoNewReads(app, ["get_task_context"]);
  await app.press("text:Checkpoints");
  await expectNoNewReads(app, ["list_checkpoints"]);
});

test("saving the project keeps the change history", async () => {
  const app = await openView("history");
  await expectNoNewReads(app, ["list_changesets", "list_agents"]);
});

test("saving the project keeps the Changes page", async () => {
  const app = await openView("changes");
  await expectNoNewReads(app, ["list_changesets", "get_changeset"]);
});

test("saving the project keeps the autonomy settings", async () => {
  const app = await openView("autonomy");
  await expectNoNewReads(app, ["get_autonomy"]);
});

test("saving the project keeps the other settings pages", async () => {
  const app = await openViews();
  for (const view of ["agents", "general", "repositories", "mcp", "skills", "storage", "secrets", "integrations"]) {
    await app.press(`id:harness-view-${view}`);
    await expectNoNewReads(app, []);
  }
});

test("the preview panel talks to the client that replaced its own", async () => {
  const app = await openView("preview");
  await pause();
  expect(screenTexts(app)).toContain("replacement preview reads 0");
  await app.press("id:harness-replace-client");
  await app.waitUntil(() => screenTexts(app).includes("replacement preview reads 1"));
});

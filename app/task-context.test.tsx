import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";
import {
  CONTEXT_TASK_EMPTY,
  CONTEXT_TASK_OTHER,
  CONTEXT_TASK_SNAPSHOT,
} from "./tests/task-context-sample";

async function openTasksBoard(file: string) {
  const app = await openHarness(file, { width: 1280, height: 800 });
  await app.waitFor("id:top-bar");
  await app.waitFor("id:workspace-nav-tasks");
  await app.press("id:workspace-nav-tasks");
  await app.waitFor("id:tasks-board");
  return app;
}

async function openContextTab(
  app: Awaited<ReturnType<typeof openTasksBoard>>,
  taskId: string,
): Promise<void> {
  await app.press(`id:task-card-${taskId}`, { position: { x: 24, y: 12 } });
  await app.waitFor("id:task-detail");
  await app.press("text:Context at start");
  await app.waitFor("id:task-detail-context");
}

test("snapshot renders sections, sources, dropped count and notes", async () => {
  const app = await openTasksBoard("./tests/test-task-context.tsx");
  await openContextTab(app, CONTEXT_TASK_SNAPSHOT);
  await app.waitFor("id:task-context-intro");
  const texts = screenTexts(app);
  expect(texts).toContain(
    "Exactly what the agent received when it started, in order. 9.4k tokens total.",
  );
  expect(texts.some((t) => t.includes("given to backend"))).toBe(true);
  const order = [
    "id:task-context-section-task",
    "id:task-context-section-overview",
    "id:task-context-section-modules",
    "id:task-context-section-code_map",
    "id:task-context-section-records",
    "id:task-context-section-rules",
    "id:task-context-section-messages",
  ];
  for (const id of order) {
    expect(app.shows(id)).toBe(true);
  }
  expect(texts).toContain("+3 left out for budget");
  expect(texts).toContain("task spec");
  expect(texts).toContain("memory record");
  expect(texts).toContain("rule");
  expect(texts).toContain("project overview");
  expect(texts).toContain("folder summary · crates/catalog");
  expect(texts).toContain(
    "symbol · crates/catalog/src/search.rs::search::find",
  );
  expect(texts).toContain("message");
  expect(texts).toContain("MODULES (2)");
  expect(texts).toContain("Keyword-only search; embeddings were unavailable.");
});

test("empty state builds live context labelled Context now", async () => {
  const app = await openTasksBoard("./tests/test-task-context-empty.tsx");
  await openContextTab(app, CONTEXT_TASK_EMPTY);
  await app.waitFor("id:task-context-empty");
  expect(screenTexts(app)).toContain(
    "This task has not been given to an agent yet.",
  );
  await app.press("id:task-context-show-now");
  await app.waitFor("id:task-context-intro");
  expect(screenTexts(app).some((t) => t.includes("Context now · built just now"))).toBe(
    true,
  );
  expect(screenTexts(app).some((t) => t.includes("when it started"))).toBe(
    false,
  );
});

test("Open Rules navigates to the Rules screen", async () => {
  const app = await openTasksBoard("./tests/test-task-context.tsx");
  await openContextTab(app, CONTEXT_TASK_SNAPSHOT);
  await app.waitFor("id:task-context-open-rules");
  await app.press("id:task-context-open-rules");
  await app.waitFor("id:rules-screen");
});

test("switching tasks reloads the context snapshot", async () => {
  const app = await openTasksBoard("./tests/test-task-context.tsx");
  await openContextTab(app, CONTEXT_TASK_SNAPSHOT);
  await app.waitFor("id:task-context-intro");
  expect(screenTexts(app).some((t) => t.includes("9.4k tokens total"))).toBe(
    true,
  );
  await app.press(`id:task-card-${CONTEXT_TASK_OTHER}`, {
    position: { x: 24, y: 12 },
  });
  await app.waitFor("id:task-detail");
  await app.press("text:Context at start");
  await app.waitFor("id:task-context-intro");
  expect(screenTexts(app).some((t) => t.includes("2.1k tokens total"))).toBe(
    true,
  );
  expect(screenTexts(app).some((t) => t.includes("9.4k tokens total"))).toBe(
    false,
  );
});

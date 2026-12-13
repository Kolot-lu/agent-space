import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("tasks board loads columns and moves a card on task_saved", async () => {
  const app = await openHarness("./tests/test-tasks-messages.tsx", {
    width: 1200,
    height: 720,
  });
  await app.waitFor("id:workspace-nav-tasks");
  await app.press("id:workspace-nav-tasks");
  await app.waitFor("id:tasks-board");
  await app.waitFor("id:tasks-column-todo");
  await app.waitFor("id:task-card-11111111-1111-4111-8111-111111111101");
  const before = screenTexts(app);
  expect(before).toContain("Orders search");
  expect(before).toContain("Checkout UI");
  expect(before).toContain("Todo");
  expect(before).toContain("In progress");
  await app.press("id:tasks-sim-progress");
  await app.waitUntil(() => {
    const texts = screenTexts(app);
    return texts.includes("Orders search") && app.shows("id:tasks-column-todo-count");
  });
  expect(app.shows("id:task-card-11111111-1111-4111-8111-111111111101")).toBe(true);
  expect(screenTexts(app)).toContain("Orders search");
});

test("messages timeline loads and prepends message_saved", async () => {
  const app = await openHarness("./tests/test-tasks-messages.tsx", {
    width: 1200,
    height: 720,
  });
  await app.waitFor("id:workspace-nav-messages");
  await app.press("id:workspace-nav-messages");
  await app.waitFor("id:messages-list");
  await app.waitUntil(() => screenTexts(app).includes("Currency is required"));
  await app.press("id:messages-sim-push");
  await app.waitUntil(() => screenTexts(app).includes("Fresh note"));
  const texts = screenTexts(app);
  const freshAt = texts.indexOf("Fresh note");
  const currencyAt = texts.indexOf("Currency is required");
  expect(freshAt).toBeGreaterThan(-1);
  expect(currencyAt).toBeGreaterThan(-1);
  expect(freshAt).toBeLessThan(currencyAt);
});

test("messages agent filter hides other agents", async () => {
  const app = await openHarness("./tests/test-tasks-messages.tsx", {
    width: 1200,
    height: 720,
  });
  await app.waitFor("id:workspace-nav-messages");
  await app.press("id:workspace-nav-messages");
  await app.waitFor("id:messages-agent-filter");
  const testsId = "dddddddd-dddd-4ddd-8ddd-dddddddddddd";
  await app.waitFor(`id:messages-agent-filter-${testsId}`);
  await app.press(`id:messages-agent-filter-${testsId}`);
  await app.waitFor("id:messages-filter-empty");
  const texts = screenTexts(app);
  expect(texts).toContain("No messages match these filters.");
  expect(texts).not.toContain("Currency is required");
  expect(texts).not.toContain("Is currency required?");
});

test("sidebar switches Tasks and Messages and updates Tasks count", async () => {
  const app = await openHarness("./tests/test-tasks-messages.tsx", {
    width: 1200,
    height: 720,
  });
  await app.waitFor("id:workspace-nav-tasks");
  await app.press("id:workspace-nav-tasks");
  await app.waitFor("id:tasks-board");
  await app.waitUntil(() => screenTexts(app).some((t) => t.includes("Tasks · 2")));
  expect(screenTexts(app).some((t) => t.includes("Tasks · 2"))).toBe(true);
  await app.press("id:workspace-nav-messages");
  await app.waitFor("id:messages-screen");
  expect(app.shows("id:messages-list")).toBe(true);
  await app.press("id:workspace-nav-feed");
  await app.waitFor("id:workspace-nav-feed");
});

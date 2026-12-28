import { expect, test, type App } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

async function openTask(name = "test-task-manage"): Promise<App> {
  const app = await openHarness(`./tests/${name}.tsx`);
  await app.waitFor("id:task-detail");
  return app;
}

function joined(app: App): string {
  return screenTexts(app).join("\n");
}

function sent(app: App): string {
  return screenTexts(app).find((t) => t.startsWith("sent:")) ?? "";
}

test("saving an edit sends only what changed and keeps the old text in the history", async () => {
  const app = await openTask();
  await app.press("id:task-edit");
  await app.type("id:task-edit-title", " v2");
  await app.press("id:task-edit-save");
  await app.waitFor("id:task-edit-form", { state: "gone" });
  expect(sent(app)).toBe('sent:{"type":"edit_task","title":"Orders API v2"}');
  expect(joined(app)).toContain("Orders API v2");
  expect(joined(app)).toContain("You changed the text");
  expect(joined(app)).not.toContain("Title: Orders API");
  await app.press("id:task-history-toggle-0");
  expect(joined(app)).toContain("Title: Orders API");
});

test("saving without a change sends nothing", async () => {
  const app = await openTask();
  await app.press("id:task-edit");
  await app.press("id:task-edit-save");
  await app.waitFor("id:task-edit-form", { state: "gone" });
  expect(sent(app)).toBe("sent:");
});

test("a refused edit says why and keeps the written text", async () => {
  const app = await openTask();
  await app.press("id:task-manage-refuse");
  await app.press("id:task-edit");
  await app.type("id:task-edit-title", "!");
  await app.press("id:task-edit-save");
  await app.waitFor("id:task-edit-error");
  expect(joined(app)).toContain("this client may only view");
  expect(app.value("id:task-edit-title")).toBe("Orders API!");
});

test("editing a task in review says that the work was made for the old text", async () => {
  const app = await openTask("test-task-manage-review");
  expect(app.layout("id:task-text-changed")).toBeNull();
  await app.press("id:task-edit");
  await app.type("id:task-edit-title", "!");
  await app.press("id:task-edit-save");
  await app.waitFor("id:task-text-changed");
});

test("cancelling asks first and sends the reason", async () => {
  const app = await openTask();
  await app.press("id:task-cancel-open");
  expect(joined(app)).toContain("Nothing of it will be merged. The agent is told to stop.");
  expect(joined(app)).toContain("0 / 500");
  await app.type("id:task-cancel-reason", "not needed");
  expect(joined(app)).toContain("10 / 500");
  expect(sent(app)).toBe("sent:");
  await app.press("id:task-cancel-confirm");
  await app.waitFor("id:task-cancelled");
  expect(sent(app)).toBe('sent:{"type":"cancel_task","reason":"not needed"}');
  expect(joined(app)).toContain("Cancelled by You");
  expect(app.layout("id:task-cancel-open")).toBeNull();
  expect(app.layout("id:task-edit")).toBeNull();
});

test("a reason over 500 characters cannot be sent", async () => {
  const app = await openTask();
  await app.press("id:task-cancel-open");
  await app.type("id:task-cancel-reason", "x".repeat(501));
  expect(joined(app)).toContain("501 / 500");
  expect(app.accessibility("id:task-cancel-confirm")?.disabled).toBeTruthy();
});

test("a cancelled task says who, when and why, and reopens", async () => {
  const app = await openTask("test-task-manage-cancelled");
  expect(joined(app)).toContain("Cancelled by backend · 2026-01-15");
  expect(joined(app)).toContain("Replaced by the new orders service.");
  await app.press("id:task-reopen");
  await app.waitFor("id:task-cancelled", { state: "gone" });
  expect(sent(app)).toBe('sent:{"type":"reopen_task"}');
  expect(app.layout("id:task-edit")).not.toBeNull();
});

test("a refused reopen says why", async () => {
  const app = await openTask("test-task-manage-cancelled");
  await app.press("id:task-manage-refuse");
  await app.press("id:task-reopen");
  await app.waitFor("id:task-reopen-error");
  expect(joined(app)).toContain("this client may only view");
});

test("a done task can neither be edited nor cancelled", async () => {
  const app = await openTask();
  await app.press("id:task-manage-done");
  expect(app.layout("id:task-edit")).toBeNull();
  expect(app.layout("id:task-cancel-open")).toBeNull();
});

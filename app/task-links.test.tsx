import { expect, test, type App } from "nsh/test";
import { linkGroups, searchTasks } from "./src/features/tasks/task-link-model";
import { openHarness, screenTexts } from "./harness";

const API = "aaaaaaaa-0000-4000-8000-000000000001";
const SCHEMA = "bbbbbbbb-0000-4000-8000-000000000002";

async function openTask(): Promise<App> {
  const app = await openHarness("./tests/test-task-links.tsx");
  await app.waitFor("id:task-decisions");
  return app;
}

function joined(app: App): string {
  return screenTexts(app).join("\n");
}

function sent(app: App): string {
  return screenTexts(app).find((t) => t.startsWith("sent:")) ?? "";
}

async function linkSchema(app: App, kind: string): Promise<void> {
  await app.press("id:task-link-toggle");
  if (kind !== "Needs") {
    await app.press(`text:${kind}`);
  }
  await app.type("id:task-link-search", "schema");
  await app.press(`id:task-link-pick-${SCHEMA}`);
  await app.waitFor("id:task-link-form", { state: "gone" });
}

test("a decision is added, numbered, and removed into the history", async () => {
  const app = await openTask();
  expect(joined(app)).toContain("Page by id, not by offset.");
  await app.type("id:task-decision-input", "Keep the old route");
  expect(joined(app)).toContain("18 / 1000");
  await app.press("id:task-decision-add");
  await app.waitFor("id:task-decision-2");
  expect(app.value("id:task-decision-input")).toBe("");
  await app.press("id:task-decision-remove-1");
  await app.waitFor("id:task-decision-2", { state: "gone" });
  expect(sent(app)).toBe("sent:add_task_decision:Keep the old route;remove_task_decision:1");
  expect(joined(app)).toContain("You removed a decision");
  await app.press("id:task-history-toggle-0");
  expect(joined(app)).toContain("Decision: Page by id, not by offset.");
});

test("a done task keeps its decisions but cannot change them", async () => {
  const app = await openTask();
  await app.press("id:harness-open-done");
  expect(app.layout("id:task-decision-input")).toBeNull();
  expect(app.layout("id:task-links")).not.toBeNull();
});

for (const [label, group, kind] of [
  ["Needs", "needs", "needs"],
  ["Together with", "with", "with"],
  ["Follow-up of", "follow_up_of", "follow_up_of"],
] as const) {
  test(`a "${label}" link is added, opens its task and is removed`, async () => {
    const app = await openTask();
    await linkSchema(app, label);
    expect(sent(app)).toBe(`sent:link_tasks:${SCHEMA},${kind},false`);
    await app.press(`id:task-link-remove-${group}-${SCHEMA}`);
    await app.waitFor(`id:task-links-${group}`, { state: "gone" });
    await linkSchema(app, label);
    await app.press(`id:task-link-open-${group}-${SCHEMA}`);
    expect(joined(app)).toContain("About Orders schema.");
  });
}

test("a \"with\" link shows on both tasks and can be removed from the other one", async () => {
  const app = await openTask();
  await linkSchema(app, "Together with");
  await app.press("id:harness-open-schema");
  await app.waitFor(`id:task-link-open-with-${API}`);
  await app.press(`id:task-link-remove-with-${API}`);
  await app.waitFor("id:task-links-with", { state: "gone" });
  expect(sent(app)).toContain(`link_tasks:${API},with,true`);
});

test("needs and follow-ups show from the other side, where they can be removed", async () => {
  const app = await openTask();
  await linkSchema(app, "Needs");
  await app.press("id:harness-open-schema");
  await app.waitFor(`id:task-link-open-needed_by-${API}`);
  await app.press(`id:task-link-remove-needed_by-${API}`);
  await app.waitFor("id:task-links-needed_by", { state: "gone" });
});

test("a refused link says why next to the links", async () => {
  const app = await openTask();
  await app.press("id:harness-refuse");
  await app.press("id:task-link-toggle");
  await app.type("id:task-link-search", "bbbbbbbb");
  await app.press(`id:task-link-pick-${SCHEMA}`);
  await app.waitFor("id:task-link-error");
  expect(joined(app)).toContain("this would close a circle of needs");
});

test("links are read from both sides and tasks found by title or id start", () => {
  const task = (id: string, extra: object = {}) =>
    ({ id, title: `Task ${id}`, depends_on: [], ...extra }) as unknown as Parameters<
      typeof linkGroups
    >[0];
  const own = task("a", { links: [{ kind: "with", task: "b" }] });
  const tasks = [
    own,
    task("b", { links: [{ kind: "with", task: "a" }] }),
    task("c", { links: [{ kind: "follow_up_of", task: "a" }] }),
  ];
  expect(linkGroups(own, tasks).map((group) => [group.id, group.items.map((item) => item.other)])).toEqual([
    ["with", ["b"]],
    ["follow_ups", ["c"]],
  ]);
  expect(searchTasks(tasks, "a", "task").map((found) => found.id)).toEqual(["b", "c"]);
  expect(searchTasks(tasks, "a", "")).toEqual([]);
});

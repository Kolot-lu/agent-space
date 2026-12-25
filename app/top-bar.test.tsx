import { expect, open, test } from "nsh/test";

test("top bar renders on projects and workspace screens", async () => {
  const projects = await open("./tests/test-top-bar-projects.tsx");
  await projects.waitFor("id:top-bar");
  expect(projects.shows("id:app-title")).toBe(true);
  expect(projects.shows("id:projects-root")).toBe(true);
  expect(projects.shows("id:top-bar-panic")).toBe(true);
  expect(projects.shows("id:top-bar-gauges")).toBe(true);
  // page links live in the sidebar, never in the top bar
  expect(projects.shows("id:nav-providers")).toBe(false);
  expect(projects.shows("id:nav-settings")).toBe(false);
  expect(projects.shows("id:top-bar-project-switcher")).toBe(false);

  const workspace = await open("./tests/test-top-bar-workspace.tsx");
  await workspace.waitFor("id:top-bar");
  expect(workspace.shows("id:top-bar-project-switcher")).toBe(true);
  expect(workspace.shows("id:top-bar-path")).toBe(true);
  expect(workspace.shows("id:workspace-sidebar")).toBe(true);
  expect(workspace.shows("id:workspace-brand")).toBe(true);
  expect(workspace.shows("id:workspace-back")).toBe(false);
  expect(workspace.shows("id:top-bar-quick-switcher")).toBe(true);
  expect(workspace.shows("id:nav-providers")).toBe(false);
  expect(workspace.texts().map(String)).toContain("~/code/shop-api");
});

test("gauges hide without load; warn class at 88; permissions at count", async () => {
  const empty = await open("./tests/test-top-bar-panic-empty.tsx");
  await empty.waitFor("id:top-bar");
  expect(empty.shows("id:top-bar-gauges")).toBe(false);
  expect(empty.shows("id:top-bar-permissions")).toBe(false);

  const warn = await open("./tests/test-top-bar-warn.tsx");
  await warn.waitFor("id:top-bar-ram-value");
  expect(warn.shows("id:top-bar-ram-value")).toBe(true);
  expect(warn.shows("id:top-bar-permissions")).toBe(true);
  expect(warn.shows("id:top-bar-permissions-count")).toBe(true);
});

test("Panic button and shortcut open the dialog; empty and preview states", async () => {
  const busy = await open("./tests/test-top-bar-panic.tsx");
  await busy.waitFor("id:panic-dialog-preview");
  expect(busy.shows("id:panic-dialog-commands")).toBe(true);
  expect(busy.shows("id:panic-dialog-agents")).toBe(true);
  expect(busy.shows("id:panic-dialog-confirm")).toBe(true);

  const nothing = await open("./tests/test-top-bar-panic-empty.tsx");
  await nothing.waitFor("id:panic-dialog-empty");
  expect(nothing.shows("id:panic-dialog-confirm")).toBe(false);
  expect(nothing.shows("id:panic-dialog-close")).toBe(true);

  const workspace = await open("./tests/test-top-bar-workspace.tsx");
  await workspace.waitFor("id:top-bar-panic");
  expect(workspace.shows("id:panic-dialog-title")).toBe(false);
  await workspace.press("id:top-bar-panic");
  await workspace.waitFor("id:panic-dialog-title");
  expect(workspace.shows("id:panic-dialog-empty")).toBe(true);
  await workspace.press("id:panic-dialog-close");
  await workspace.waitUntil(() => !workspace.shows("id:panic-dialog-title"));

  await workspace.keyboard.press("mod+shift+escape");
  await workspace.waitFor("id:panic-dialog-title");
});

test("project switcher opens from the top bar", async () => {
  const app = await open("./tests/test-top-bar-switcher.tsx");
  await app.waitFor("id:top-bar-project-menu");
  expect(app.shows("id:top-bar-project-search")).toBe(true);
  expect(app.shows("id:top-bar-all-projects")).toBe(true);
  expect(app.shows("id:top-bar-new-project")).toBe(true);
});

test("Panic result line shows after a successful panic", async () => {
  const app = await open("./tests/test-top-bar-result.tsx");
  await app.waitFor("id:panic-result-line");
  expect(app.texts().map(String)).toContain(
    "Stopped: 5 commands, 3 agents paused",
  );
});

import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("sidebar pins coordinator first and shows status labels", async () => {
  const app = await openHarness("./tests/test-workspace-static.tsx");
  const texts = screenTexts(app);
  expect(texts).toContain("Kolot Agent Space");
  expect(texts.some((t) => /agents/i.test(t))).toBe(true);
  expect(texts).toContain("Feed");
  expect(texts).toContain("coordinator");
  expect(texts).toContain("backend");
  expect(texts).toContain("frontend");
  expect(texts).toContain("tests");
  const coordinatorAt = texts.indexOf("coordinator");
  const backendAt = texts.indexOf("backend");
  const frontendAt = texts.indexOf("frontend");
  expect(coordinatorAt).toBeGreaterThan(-1);
  expect(coordinatorAt).toBeLessThan(backendAt);
  expect(backendAt).toBeLessThan(frontendAt);
  expect(texts).toContain("Running");
  expect(texts).toContain("coordinator");
});

test("sidebar header shows the mark and product name", async () => {
  const app = await openHarness("./tests/test-workspace-static.tsx");
  expect(app.shows("id:workspace-brand")).toBe(true);
  expect(app.shows("id:workspace-mark")).toBe(true);
  expect(app.shows("id:workspace-wordmark")).toBe(true);
  expect(screenTexts(app)).toContain("Kolot Agent Space");
  expect(app.accessibility("id:workspace-brand")?.label).toBe("Kolot Agent Space");
});

test("sidebar chrome keeps brand + footer; top-bar controls stay out of the sidebar", async () => {
  const app = await openHarness("./tests/test-workspace-chrome.tsx");
  expect(app.shows("id:app-title")).toBe(false);
  expect(app.shows("id:app-mark")).toBe(false);
  expect(app.shows("id:nav-providers")).toBe(false);
  expect(app.shows("id:workspace-brand")).toBe(true);
  expect(app.shows("id:workspace-wordmark")).toBe(true);
  expect(screenTexts(app)).toContain("Kolot Agent Space");
  expect(app.shows("id:workspace-nav-commands")).toBe(true);
  expect(app.shows("id:workspace-nav-app-settings")).toBe(true);
  expect(app.shows("id:workspace-nav-providers")).toBe(true);
  expect(screenTexts(app)).toContain("Providers");
  expect(screenTexts(app)).not.toContain("Doctor");
});

test("project section follows the design order with the Agents page entry", async () => {
  const app = await openHarness("./tests/test-workspace-chrome.tsx");
  const texts = screenTexts(app);
  const order = ["Feed", "Agents", "Tasks", "Plan", "Messages", "Memory", "Rules", "Project settings"];
  const at = order.map((label) => texts.indexOf(label));
  expect(at.every((index) => index >= 0)).toBe(true);
  expect([...at].sort((a, b) => a - b)).toEqual(at);
  expect(app.shows("id:workspace-nav-agents")).toBe(true);
});

test("status pills render an icon and a label", async () => {
  const app = await openHarness("./tests/test-workspace-static.tsx");
  expect(app.shows("id:workspace-detail-status")).toBe(true);
  expect(app.shows("id:workspace-detail-status-icon")).toBe(true);
  expect(screenTexts(app)).toContain("Running");
});

test("empty agents list shows empty state", async () => {
  const app = await openHarness("./tests/test-workspace-empty.tsx");
  expect(screenTexts(app)).toContain("No agents yet");
});

test("sidebar with 30 agents uses Scroll and lists the last worker", async () => {
  const app = await openHarness("./tests/test-workspace-many-agents.tsx", {
    width: 400,
    height: 320,
  });
  await app.waitFor("id:workspace-agent-list");
  const texts = screenTexts(app);
  expect(texts).toContain("coordinator");
  expect(texts).toContain("worker-30");
});

test("agents group expands and collapses; row selects agent", async () => {
  const app = await openHarness("./tests/test-agent-nav.tsx");
  await app.waitFor("id:workspace-agent-list");
  expect(screenTexts(app)).toContain("backend");
  await app.press("id:workspace-agents-toggle");
  await app.waitUntil(() => !app.shows("id:workspace-agent-list"));
  // collapsed: the Agents row keeps the count
  expect(app.shows("id:workspace-nav-agents-count")).toBe(true);
  await app.press("id:workspace-agents-toggle");
  await app.waitFor("id:workspace-agent-list");
  await app.waitFor("id:agent-nav-selected-feed");
  await app.press("id:workspace-agent-cccccccc-cccc-4ccc-8ccc-cccccccccccc");
  await app.waitFor("id:agent-nav-selected-backend");
});

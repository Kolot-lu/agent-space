import { expect, test } from "nsh/test";
import { SAMPLE_AGENTS } from "./src/features/workspace/sample-agents";
import { openHarness, screenTexts } from "./harness";

const ROW = `id:workspace-agent-${SAMPLE_AGENTS.find((agent) => agent.name === "backend")!.id}`;

test("a sidebar row follows the agent's status after it is on screen", async () => {
  const app = await openHarness("./tests/test-agent-status-live.tsx");
  await app.waitFor("id:status-live-root");
  const before = app.accessibility(ROW)?.label;
  expect(before).toContain("backend, ");
  expect(before).not.toContain("Paused");
  await app.press("id:status-live-pause");
  expect(app.accessibility(ROW)?.label).toContain("backend, Paused");
});

test("an open quick switcher follows the agent's status", async () => {
  const app = await openHarness("./tests/test-agent-status-live.tsx");
  await app.waitFor("id:status-live-root");
  await app.press("id:status-live-later");
  await app.press("id:status-live-switcher");
  await app.waitFor("id:quick-switcher");
  expect(screenTexts(app)).toContain("backend");
  expect(JSON.stringify(app.accessibility("id:quick-switcher"))).not.toContain("Failed");
  await app.waitUntil(() => JSON.stringify(app.accessibility("id:quick-switcher")).includes("Failed"));
});

test("every state is named on its icon, and a new permission request shows at once", async () => {
  const app = await openHarness("./tests/test-agent-states.tsx");
  await app.waitFor("id:agent-states");
  const row = (name: string) => app.accessibility(`id:workspace-agent-agent-${name}`)?.label;
  expect(row("working")).toContain("working, Running");
  expect(row("command")).toContain("command, Waiting for command");
  expect(row("question")).toContain("question, Needs you");
  expect(row("stopped")).toContain("stopped, Stopped");
  expect(row("ready")).toContain("ready, Idle");
  await app.press("id:agent-states-ask");
  expect(row("ready")).toContain("ready, Needs you");
});

test("the provider logo stands in one column whatever the row holds on the right", async () => {
  const app = await openHarness("./tests/test-agent-states.tsx");
  await app.waitFor("id:agent-states");
  // Rows with a time, with a shortcut and with neither (past the ninth).
  const columns = [
    "working", "starting", "command", "permission", "question", "limit",
    "ready", "asleep", "paused", "queued", "stopped", "failed",
  ].map((name) => app.layout(`id:workspace-agent-agent-${name}-provider`)?.x);
  expect(columns[0]).toBeDefined();
  expect(new Set(columns).size).toBe(1);
});

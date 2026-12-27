import { expect, test, type App } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

const AGENT = {
  coordinator: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
  backend: "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
  frontend: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
  tests: "dddddddd-dddd-4ddd-8ddd-dddddddddddd",
};

async function openWindowOf(name: keyof typeof AGENT): Promise<App> {
  const app = await openHarness("./tests/test-remove-agent.tsx", { width: 1200, height: 800 });
  await app.waitFor(`id:workspace-agent-${AGENT[name]}`);
  await app.press(`id:workspace-agent-${AGENT[name]}`);
  await app.waitFor("id:workspace-detail-name");
  return app;
}

async function ask(app: App): Promise<void> {
  await app.press("id:workspace-remove");
  await app.waitFor("id:remove-agent");
}

test("removing an agent asks first, then drops it and closes its window", async () => {
  const app = await openWindowOf("backend");
  await ask(app);
  expect(screenTexts(app)).toContain("Remove backend?");
  expect(screenTexts(app).join("\n")).toContain("Nothing on disk is deleted");
  expect(screenTexts(app)).not.toContain("remove:backend:first");
  await app.press("id:remove-agent-confirm");
  await app.waitFor("id:remove-agent", { state: "gone" });
  expect(screenTexts(app)).toContain("remove:backend:first");
  await app.waitFor(`id:workspace-agent-${AGENT.backend}`, { state: "gone" });
  expect(app.shows("id:workspace-detail-name")).toBe(false);
});

test("unsaved work and a running command are listed and need a second yes", async () => {
  const app = await openWindowOf("frontend");
  await ask(app);
  await app.press("id:remove-agent-confirm");
  await app.waitUntil(() => screenTexts(app).includes("Remove anyway"));
  expect(screenTexts(app)).toContain("/work/frontend (kas/frontend)");
  expect(screenTexts(app)).toContain("5 uncommitted files: src/a.ts, src/b.ts (+3 more)");
  expect(screenTexts(app)).toContain("1 unmerged commit: feat: cart");
  expect(screenTexts(app)).toContain("Running: cargo test");
  expect(app.shows(`id:workspace-agent-${AGENT.frontend}`)).toBe(true);
  await app.press("id:remove-agent-confirm");
  await app.waitFor(`id:workspace-agent-${AGENT.frontend}`, { state: "gone" });
  expect(screenTexts(app)).toContain("remove:frontend:confirmed");
});

test("Cancel keeps the agent", async () => {
  const app = await openWindowOf("backend");
  await ask(app);
  await app.press("id:remove-agent-cancel");
  await app.waitFor("id:remove-agent", { state: "gone" });
  expect(app.shows(`id:workspace-agent-${AGENT.backend}`)).toBe(true);
});

test("a refusal is shown as the daemon says it", async () => {
  const app = await openWindowOf("tests");
  await ask(app);
  await app.press("id:remove-agent-confirm");
  await app.waitFor("id:remove-agent-error");
  expect(screenTexts(app).join("\n")).toContain("tasks wait for approval: Cart page");
  expect(app.shows(`id:workspace-agent-${AGENT.tests}`)).toBe(true);
});

test("an agent removed from another window leaves the list, its window and the question", async () => {
  const app = await openWindowOf("backend");
  await app.press("id:remove-elsewhere");
  await ask(app);
  await app.waitFor(`id:workspace-agent-${AGENT.backend}`, { state: "gone" });
  await app.waitFor("id:remove-agent", { state: "gone" });
  expect(app.shows("id:workspace-detail-name")).toBe(false);
});

test("the Agents page offers removal for workers only", async () => {
  const app = await openWindowOf("backend");
  await app.press("id:workspace-nav-agents");
  await app.waitFor("id:agents-page-remove-backend");
  expect(app.shows("id:agents-page-row-coordinator")).toBe(true);
  expect(app.shows("id:agents-page-remove-coordinator")).toBe(false);
  await app.press("id:agents-page-remove-backend");
  await app.waitFor("id:remove-agent");
});

test("a removed agent is named in messages but not listed", async () => {
  const app = await openWindowOf("backend");
  await app.press("id:workspace-nav-messages");
  await app.waitUntil(() => screenTexts(app).includes("Handed over"));
  expect(screenTexts(app).join("\n")).toContain("old-core");
  expect(app.shows("id:workspace-agent-99999999-9999-4999-8999-999999999999")).toBe(false);
});

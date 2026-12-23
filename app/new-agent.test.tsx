import { expect, open, test } from "nsh/test";

const HARNESS = "./tests/test-new-agent.tsx";
const SIZE = { platform: "macos" as const, width: 1100, height: 800 };
const NEW_ID = "ffffffff-ffff-4fff-8fff-ffffffffffff";

function spawnText(app: { texts: () => unknown[] }): string {
  const texts = app.texts().map((item) => String(item));
  return texts.find((item) => item.includes('"type":"spawn_agent"')) ?? "";
}

function resolveText(app: { texts: () => unknown[] }): string {
  const texts = app.texts().map((item) => String(item));
  return texts.find((item) => item.includes('"type":"resolve_model"')) ?? "";
}

async function openSheet() {
  const app = await open(HARNESS, SIZE);
  await app.waitFor("id:workspace-agents-new");
  await app.press("id:workspace-agents-new");
  await app.waitFor("id:new-agent-sheet");
  return app;
}

test("the plus button opens the new agent sheet", async () => {
  const app = await open(HARNESS, SIZE);
  await app.waitFor("id:workspace-agents-new");
  expect(app.shows("id:new-agent-sheet")).toBe(false);
  await app.press("id:workspace-agents-new");
  await app.waitFor("id:new-agent-sheet");
  expect(app.shows("id:new-agent-name")).toBe(true);
});

test("submitting empty shows name and role errors and does not spawn", async () => {
  const app = await openSheet();
  await app.press("id:new-agent-create");
  await app.waitFor("id:new-agent-name-error");
  await app.waitFor("id:new-agent-role-error");
  expect(app.shows("id:new-agent-sheet")).toBe(true);
  expect(spawnText(app)).toBe("");
});

test("typing role backend pre-fills the resolved model", async () => {
  const app = await openSheet();
  await app.type("id:new-agent-role", "backend");
  await app.waitUntil(() => resolveText(app).includes('"role":"backend"'));
  expect(resolveText(app)).toContain('"type":"resolve_model"');
  expect(resolveText(app)).toContain('"kind":"worker"');
  await app.waitUntil(() =>
    app.texts().map((item) => String(item)).includes("sonnet"),
  );
  expect(app.texts().map((item) => String(item))).toContain("sonnet");
  expect(app.texts().map((item) => String(item))).toContain("Claude Code");
});

test("changing the provider blocks later role resolves from overwriting", async () => {
  const app = await openSheet();
  await app.type("id:new-agent-role", "backend");
  await app.waitUntil(() =>
    app.texts().map((item) => String(item)).includes("sonnet"),
  );
  await app.press("id:new-agent-model-provider");
  await app.waitFor("id:new-agent-model-provider-option-cursor");
  await app.press("id:new-agent-model-provider-option-cursor");
  await app.waitUntil(() =>
    app.texts().map((item) => String(item)).includes("gpt-5"),
  );
  await app.type("id:new-agent-role", "frontend");
  await new Promise((resolve) => setTimeout(resolve, 500));
  expect(resolveText(app)).toContain('"role":"backend"');
  expect(resolveText(app)).not.toContain('"role":"frontend"');
  expect(app.texts().map((item) => String(item))).toContain("gpt-5");
  expect(app.texts().map((item) => String(item))).not.toContain("opus");
});

test("Create sends spawn_agent then selects the new agent", async () => {
  const app = await openSheet();
  await app.type("id:new-agent-name", "qa");
  await app.type("id:new-agent-role", "backend");
  await app.waitUntil(() =>
    app.texts().map((item) => String(item)).includes("sonnet"),
  );
  await app.press("id:new-agent-create");
  await app.waitUntil(() => spawnText(app).includes('"type":"spawn_agent"'));
  const sent = spawnText(app);
  expect(sent).toContain('"name":"qa"');
  expect(sent).toContain('"role":"backend"');
  expect(sent).toContain('"kind":"worker"');
  expect(sent).toContain('"provider":"claude"');
  expect(sent).toContain('"model":"sonnet"');
  expect(sent).toContain('"permission_mode":"manual"');
  await app.waitFor("id:new-agent-sheet", { state: "gone" });
  await app.waitFor(`id:workspace-agent-${NEW_ID}`);
});

test("a daemon spawn error stays visible and keeps the values", async () => {
  const app = await open(HARNESS, SIZE);
  await app.waitFor("id:workspace-agents-new");
  await app.press("id:new-agent-fail-next");
  await app.press("id:workspace-agents-new");
  await app.waitFor("id:new-agent-sheet");
  await app.type("id:new-agent-name", "qa");
  await app.type("id:new-agent-role", "backend");
  await app.waitUntil(() =>
    app.texts().map((item) => String(item)).includes("sonnet"),
  );
  await app.press("id:new-agent-create");
  await app.waitFor("id:new-agent-error");
  expect(app.texts().map((item) => String(item))).toContain("role is not allowed");
  expect(app.value("id:new-agent-name")).toBe("qa");
  expect(app.value("id:new-agent-role")).toBe("backend");
  expect(app.shows("id:new-agent-sheet")).toBe(true);
  expect(spawnText(app)).toContain('"type":"spawn_agent"');
});

test("Cmd+K New agent opens the sheet", async () => {
  const app = await open(HARNESS, SIZE);
  await app.waitFor("id:workspace-agents-new");
  await app.keyboard.press("mod+k");
  await app.waitFor("id:quick-switcher");
  for (const key of ["s", "p", "a", "w", "n"]) {
    await app.keyboard.press(key);
  }
  await app.waitUntil(() =>
    app.texts().map((item) => String(item)).includes("New agent"),
  );
  await app.keyboard.press("enter");
  await app.waitFor("id:new-agent-sheet");
  expect(app.shows("id:new-agent-name")).toBe(true);
});

test("a signed-out provider shows a banner and signs in without leaving the sheet", async () => {
  const app = await openSheet();
  await app.type("id:new-agent-role", "backend");
  await app.waitFor("id:provider-blocked-banner");
  await app.press("id:provider-blocked-setup");
  await app.waitFor("id:provider-sign-in-dialog");
  await app.press("id:sign-in-card-claude-sign-in");
  await app.waitUntil(() => !app.shows("id:provider-sign-in-dialog"));
  expect(app.shows("id:provider-blocked-banner")).toBe(false);
  expect(app.shows("id:new-agent-sheet")).toBe(true);
});

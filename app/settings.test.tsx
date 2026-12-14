import { expect, open, test } from "nsh/test";

function commandText(texts: readonly unknown[]): string {
  return texts.map((item) => String(item)).find((item) => item.startsWith("{")) ?? "";
}

test("settings shows catalog display names and the Coming soon group", async () => {
  const app = await open("./tests/test-settings.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:global-coordinator-effort");
  expect(app.texts().map((item) => String(item))).toContain("Claude Code");
  expect(app.texts().map((item) => String(item))).not.toContain("AVAILABLE");
  expect(app.texts().map((item) => String(item))).not.toContain("fake");
  await app.press("id:global-worker-provider");
  await app.waitFor("id:global-worker-provider-coming-soon");
  expect(app.texts().map((item) => String(item))).toContain("AVAILABLE");
  expect(app.shows("id:global-worker-provider-option-codex")).toBe(true);
  expect(app.shows("id:global-worker-provider-option-fake")).toBe(false);
  await app.press("id:global-worker-provider-option-codex");
  expect(app.shows("id:global-worker-provider-coming-soon")).toBe(true);
  expect(app.texts().map((item) => String(item))).toContain("Claude Code");
  expect(app.texts().map((item) => String(item))).not.toContain("Codex CLI ·");
});

test("Not set up appears for a provider Doctor marks as not ready", async () => {
  const app = await open("./tests/test-settings.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:global-coordinator-effort");
  await app.press("id:global-coordinator-provider");
  await app.waitFor("id:global-coordinator-provider-option-cursor");
  await app.press("id:global-coordinator-provider-option-cursor");
  await app.waitFor("id:global-coordinator-provider-not-set-up");
  expect(app.texts().map((item) => String(item))).toContain("Not set up");
  expect(app.shows("id:global-coordinator-provider-setup")).toBe(true);
});

test("coordinator picker hides the provider without MCP", async () => {
  const app = await open("./tests/test-settings.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:global-coordinator-effort");
  await app.press("id:global-coordinator-provider");
  await app.waitFor("id:global-coordinator-provider-option-cursor");
  expect(app.shows("id:global-coordinator-provider-option-claude")).toBe(true);
  expect(app.shows("id:global-coordinator-provider-option-cursor")).toBe(true);
  expect(app.shows("id:global-coordinator-provider-option-codex")).toBe(false);
});

test("changing the provider resets the model and shows or hides effort", async () => {
  const app = await open("./tests/test-settings.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:global-coordinator-effort");
  await app.press("id:global-coordinator-provider");
  await app.waitFor("id:global-coordinator-provider-option-cursor");
  await app.press("id:global-coordinator-provider-option-cursor");
  await app.waitUntil(() => {
    const texts = app.texts().map((item) => String(item));
    return texts.includes("gpt-5") && !texts.includes("opus");
  });
  expect(app.shows("id:global-coordinator-effort")).toBe(false);
  await app.press("id:global-coordinator-provider");
  await app.waitFor("id:global-coordinator-provider-option-claude");
  await app.press("id:global-coordinator-provider-option-claude");
  await app.waitFor("id:global-coordinator-effort");
  expect(app.texts().map((item) => String(item))).toContain("opus");
  expect(app.texts().map((item) => String(item))).not.toContain("gpt-5");
});

test("Save sends set_global_models with the edited effort", async () => {
  const app = await open("./tests/test-settings.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:global-coordinator-save");
  expect(app.enabled("id:global-coordinator-save")).toBe(false);
  await app.press("id:global-coordinator-effort-low");
  await app.waitUntil(() => app.enabled("id:global-coordinator-save"));
  await app.press("id:global-coordinator-save");
  await app.waitUntil(() => {
    const sent = commandText(app.texts());
    return sent.includes('"type":"set_global_models"') && sent.includes('"reasoning_effort":"low"');
  });
  const sent = commandText(app.texts());
  expect(sent).toContain('"provider":"claude"');
  expect(sent).toContain('"model":"opus"');
  expect(sent).toContain('"reasoning_effort":"low"');
});

test("a daemon validation error stays on the card and keeps the edit", async () => {
  const app = await open("./tests/test-settings.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:global-coordinator-effort-low");
  await app.press("id:global-coordinator-effort-low");
  await app.waitUntil(() => app.enabled("id:global-coordinator-save"));
  await app.press("id:settings-fail-next");
  await app.press("id:global-coordinator-save");
  await app.waitFor("id:global-coordinator-error");
  expect(app.texts().map((item) => String(item))).toContain("model is not available");
  expect(app.enabled("id:global-coordinator-save")).toBe(true);
});

test("project override saves then resets to global defaults", async () => {
  const app = await open("./tests/test-settings.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:settings-open-project");
  await app.press("id:settings-open-project");
  await app.waitFor("id:project-defaults-using-global");
  await app.press("id:project-defaults-override");
  await app.waitFor("id:project-defaults-save");
  expect(app.shows("id:project-defaults-using-global")).toBe(false);
  expect(app.enabled("id:project-defaults-save")).toBe(true);
  await app.press("id:project-defaults-save");
  await app.waitUntil(() => {
    const sent = commandText(app.texts());
    return sent.includes('"type":"set_project_models"') && sent.includes('"defaults"');
  });
  await app.press("id:project-defaults-reset");
  await app.waitUntil(() => {
    const sent = commandText(app.texts());
    return sent.includes('"type":"set_project_models"') && !sent.includes('"defaults"');
  });
  await app.waitFor("id:project-defaults-using-global");
});

test("adding a role override then removing it", async () => {
  const app = await open("./tests/test-settings.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:settings-open-project");
  await app.press("id:settings-open-project");
  await app.waitFor("id:role-add");
  await app.press("id:role-add");
  await app.waitFor("id:role-add-name");
  await app.type("id:role-add-name", "backend");
  await app.waitUntil(() => app.value("id:role-add-name") === "backend");
  await app.press("id:role-add-save");
  await app.waitFor("id:role-row-backend");
  await app.press("id:role-edit-backend");
  await app.waitFor("id:role-remove-backend");
  await app.press("id:role-remove-backend");
  await app.waitFor("id:role-row-backend", { state: "gone" });
  expect(app.shows("id:role-row-backend")).toBe(false);
  await app.waitUntil(() => {
    const sent = commandText(app.texts());
    return (
      sent.includes('"type":"set_role_model"') &&
      sent.includes('"role":"backend"') &&
      !sent.includes('"model"')
    );
  });
});

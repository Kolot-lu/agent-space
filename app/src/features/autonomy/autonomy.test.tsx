import { expect, open, test } from "nsh/test";

function joined(app: { texts: () => unknown[] }): string {
  return app.texts().map((item) => String(item)).join("\n");
}

async function openAutonomy(file: string, height: number) {
  return open(file, { platform: "macos", width: 1100, height });
}

async function pressSemi(app: Awaited<ReturnType<typeof open>>): Promise<void> {
  await app.waitFor("id:top-bar-autonomy-seg-semi");
  await app.waitUntil(() => app.enabled("id:top-bar-autonomy-seg-semi"));
  await app.press("id:top-bar-autonomy-seg-semi");
}

test("clicking Semi sends set_autonomy_policy and keeps the previous budget", async () => {
  const app = await openAutonomy("./autonomy-harness-switch.tsx", 200);
  await pressSemi(app);
  await app.waitUntil(() =>
    joined(app).includes('"type":"set_autonomy_policy"'),
  );
  const log = joined(app);
  expect(log.includes('"mode":"semi"')).toBe(true);
  expect(log.includes('"max_tokens":5000000')).toBe(true);
  expect(log.includes('"max_minutes":60')).toBe(true);
});

test("the autonomy switch is disabled while a mode change is in flight", async () => {
  const app = await openAutonomy("./autonomy-harness-switch-delay.tsx", 200);
  await pressSemi(app);
  await app.waitUntil(() => !app.enabled("id:top-bar-autonomy-seg-auto"));
  expect(app.enabled("id:top-bar-autonomy-seg-auto")).toBe(false);
  await app.waitUntil(() => app.enabled("id:top-bar-autonomy-seg-auto"));
});

test("the switch updates when autonomy_changed arrives", async () => {
  const app = await openAutonomy("./autonomy-harness-switch.tsx", 200);
  await app.waitFor("id:autonomy-harness-remote");
  await app.press("id:autonomy-harness-remote");
  await app.waitUntil(() => joined(app).includes('"type":"get_autonomy"'));
  await app.waitUntil(() => app.enabled("id:top-bar-autonomy-seg-auto"));
  await app.press("id:top-bar-autonomy-seg-auto");
  expect(joined(app).includes('"type":"set_autonomy_policy"')).toBe(false);
});

test("settings load, edit and save send the edited policy", async () => {
  const app = await openAutonomy("./autonomy-harness-settings.tsx", 900);
  await app.waitFor("id:autonomy-settings");
  expect(joined(app)).toContain("Running · 1.2M tokens · 34 min used");
  await app.press("id:autonomy-mode-auto");
  await app.clear("id:autonomy-tokens-input");
  await app.type("id:autonomy-tokens-input", "500k");
  await app.press("id:autonomy-save");
  await app.waitFor("id:autonomy-save-ok");
  const log = joined(app);
  expect(log.includes('"type":"set_autonomy_policy"')).toBe(true);
  expect(log.includes('"mode":"auto"')).toBe(true);
  expect(log.includes('"max_tokens":500000')).toBe(true);
});

test("invalid token input blocks Save", async () => {
  const app = await openAutonomy("./autonomy-harness-settings.tsx", 900);
  await app.waitFor("id:autonomy-tokens-input");
  await app.clear("id:autonomy-tokens-input");
  await app.type("id:autonomy-tokens-input", "0");
  await app.waitFor("id:autonomy-tokens-error");
  expect(app.enabled("id:autonomy-save")).toBe(false);
});

test("Pause in settings calls pause_autonomy and offers Resume", async () => {
  const app = await openAutonomy("./autonomy-harness-settings.tsx", 900);
  await app.waitFor("id:autonomy-pause");
  expect(joined(app)).toContain("Agents already working carry on.");
  await app.press("id:autonomy-pause");
  await app.waitFor("id:feed-autonomy-resume");
  expect(joined(app)).toContain('"type":"pause_autonomy"');
  expect(app.shows("id:autonomy-pause")).toBe(false);
});

test("stopped settings show Resume and call resume_autonomy", async () => {
  const app = await openAutonomy("./autonomy-harness-stopped.tsx", 900);
  await app.waitFor("id:autonomy-settings");
  await app.waitFor("id:feed-autonomy-resume");
  await app.press("id:feed-autonomy-resume");
  await app.waitUntil(() => joined(app).includes('"type":"resume_autonomy"'));
  await app.waitFor("id:feed-autonomy-banner", { state: "gone" });
});

test("the switcher marks a stopped project", async () => {
  const app = await openAutonomy("./autonomy-harness-switcher.tsx", 500);
  await app.waitFor("id:top-bar-project-menu");
  await app.waitFor(
    "id:top-bar-project-stopped-22222222-2222-4222-8222-222222222222",
  );
  expect(joined(app)).toContain("Stopped");
});

test("a failing get_autonomy does not break the switcher list", async () => {
  const app = await openAutonomy("./autonomy-harness-switcher-fail.tsx", 500);
  await app.waitFor("id:top-bar-project-menu");
  expect(
    app.shows("id:top-bar-project-11111111-1111-4111-8111-111111111111"),
  ).toBe(true);
  expect(
    app.shows("id:top-bar-project-22222222-2222-4222-8222-222222222222"),
  ).toBe(true);
  expect(
    app.shows("id:top-bar-project-stopped-22222222-2222-4222-8222-222222222222"),
  ).toBe(false);
});

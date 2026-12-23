import { expect, test } from "nsh/test";
import { allTexts as texts, openShot } from "./test-support";

const panel = (name: string) => openShot(name, "id:updates-panel", { width: 1200, height: 900 });

test("Settings shows version, last check and the available version", async () => {
  const app = await panel("settings");
  expect(texts(app)).toContain("Agent Space 0.7.4 · checked 3 h ago");
  expect(app.shows("id:updates-available")).toBe(true);
  expect(texts(app)).toContain("When agents are idle");
  expect(texts(app)).toContain("Only when I click Update");
});

test("the switch and the install mode save through set_update_settings", async () => {
  const app = await panel("settings");
  await app.press("id:updates-check-auto");
  await app.waitUntil(() => texts(app).includes('"set_update_settings","settings":{"check":false,"install":"when_idle"}'));
  await app.press("id:updates-install-mode-manual");
  await app.waitUntil(() => texts(app).includes('"settings":{"check":false,"install":"manual"}'));
});

test("Check now sends check_for_update", async () => {
  const app = await panel("settings");
  await app.press("id:updates-check");
  await app.waitUntil(() => texts(app).includes('"check_for_update"'));
});

test("manual mode is the selected option", async () => {
  const app = await panel("settings-manual");
  expect(app.shows("id:updates-install-mode-manual")).toBe(true);
});

test("a build that cannot install shows its reason", async () => {
  const app = await panel("settings-cannot-install");
  expect(app.shows("id:updates-cannot-install")).toBe(true);
  expect(texts(app)).toContain("Update with your package manager or re-run the install script.");
});

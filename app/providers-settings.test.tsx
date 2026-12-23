import { expect, open, test } from "nsh/test";

const HARNESS = "./tests/test-providers-settings.tsx";
const SIZE = { platform: "macos" as const, width: 1300, height: 900 };

function lastAction(app: { texts: () => unknown[] }): string {
  return (
    app.texts().map((item) => String(item)).find((item) => item.startsWith("last: ")) ?? ""
  );
}

test("Providers page shows settings actions on a ready provider", async () => {
  const app = await open(HARNESS, SIZE);
  await app.waitFor("id:providers-settings");
  for (const action of ["update", "switch", "sign-out", "reinstall", "remove"]) {
    expect(app.shows(`id:settings-provider-claude-${action}`)).toBe(true);
  }
  // A provider that is not ready keeps its setup card.
  expect(app.shows("id:settings-provider-cursor-sign-in")).toBe(true);
});

test("Update and Switch account run right away", async () => {
  const app = await open(HARNESS, SIZE);
  await app.waitFor("id:settings-provider-claude-update");
  await app.press("id:settings-provider-claude-update");
  await app.waitUntil(() => lastAction(app) === "last: update");
  await app.press("id:settings-provider-claude-switch");
  await app.waitUntil(() => lastAction(app) === "last: switch");
});

test("Sign out, Reinstall and Remove ask for confirmation first", async () => {
  const app = await open(HARNESS, SIZE);
  await app.waitFor("id:settings-provider-claude-remove");
  await app.press("id:settings-provider-claude-remove");
  await app.waitFor("id:settings-provider-claude-confirm");
  expect(lastAction(app)).toBe("last: none");
  await app.press("id:settings-provider-claude-confirm-no");
  expect(app.shows("id:settings-provider-claude-remove")).toBe(true);
  await app.press("id:settings-provider-claude-reinstall");
  await app.press("id:settings-provider-claude-confirm-yes");
  await app.waitUntil(() => lastAction(app) === "last: reinstall");
  await app.press("id:settings-provider-claude-sign-out");
  await app.press("id:settings-provider-claude-confirm-yes");
  await app.waitUntil(() => lastAction(app) === "last: sign_out");
});

test("Settings nav reaches Diagnostics with the doctor table", async () => {
  const app = await open(HARNESS, SIZE);
  await app.waitFor("id:app-settings-nav-diagnostics");
  await app.press("id:app-settings-nav-diagnostics");
  await app.waitFor("id:doctor-table-header");
  expect(app.texts().map((item) => String(item))).toContain("Diagnostics");
  expect(app.shows("id:doctor-continue")).toBe(false);
});

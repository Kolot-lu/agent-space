import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("top bar shows Providers on Settings and navigates back", async () => {
  const app = await openHarness("./tests/test-shell-nav.tsx");
  expect(app.shows("id:nav-providers")).toBe(true);
  expect(app.shows("id:nav-projects")).toBe(true);
  expect(app.shows("id:nav-settings")).toBe(false);
  await app.press("id:nav-providers");
  await app.waitFor("id:providers-root");
  expect(app.shows("id:nav-providers")).toBe(false);
  expect(app.shows("id:nav-settings")).toBe(true);
});

test("top bar shows Providers on Gallery and navigates back", async () => {
  const app = await openHarness("./tests/test-shell-gallery.tsx");
  expect(app.shows("id:nav-providers")).toBe(true);
  await app.press("id:nav-providers");
  await app.waitFor("id:providers-root");
  expect(app.shows("id:providers-root")).toBe(true);
});

test("Gallery button and status text are hidden when not in dev mode", async () => {
  const app = await openHarness("./tests/test-chrome-prod.tsx");
  expect(app.shows("id:nav-gallery")).toBe(false);
  expect(app.shows("id:conn-status")).toBe(false);
  expect(app.shows("id:nav-providers")).toBe(true);
  expect(screenTexts(app).some((text) => text.includes("status:"))).toBe(false);
  expect(screenTexts(app).some((text) => text.includes("daemon 0.0.0"))).toBe(false);
});

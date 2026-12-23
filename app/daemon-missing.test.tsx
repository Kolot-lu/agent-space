import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("a missing daemon shows the install command instead of provider setup", async () => {
  const app = await openHarness("./tests/test-daemon-missing.tsx", { width: 1200, height: 900 });
  expect(app.shows("id:daemon-missing")).toBe(true);
  expect(screenTexts(app).some((text) => text.includes("install.sh"))).toBe(true);
  expect(app.shows("id:providers-title")).toBe(false);
  expect(app.shows("id:daemon-missing-retry")).toBe(true);
});

test("Copy command confirms with Copied", async () => {
  const app = await openHarness("./tests/test-daemon-missing.tsx", { width: 1200, height: 900 });
  await app.press("id:daemon-missing-copy");
  expect(screenTexts(app)).toContain("Copied");
});

test("on Windows the card asks for an app restart and has no Retry", async () => {
  const app = await openHarness("./tests/test-daemon-missing-windows.tsx", {
    width: 1200,
    height: 900,
  });
  expect(screenTexts(app).some((text) => text.includes("restart the app"))).toBe(true);
  expect(app.shows("id:daemon-missing-retry")).toBe(false);
  expect(screenTexts(app).some((text) => text.includes("install.ps1"))).toBe(true);
});

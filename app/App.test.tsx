import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("shows chrome with connection status", async () => {
  const app = await openHarness("./tests/test-chrome.tsx");
  expect(app.shows("id:app-title")).toBe(true);
  expect(app.shows("id:app-mark")).toBe(true);
  expect(screenTexts(app)).toContain("Kolot Agent Space");
  expect(screenTexts(app).some((t) => t.includes("status:"))).toBe(true);
});

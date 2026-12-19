import { expect, open, test } from "nsh/test";

test("usage button shows the highest known percent", async () => {
  const app = await open("./tests/test-usage-button.tsx");
  await app.waitFor("id:top-bar-usage");
  await app.waitFor("id:top-bar-usage-percent");
  expect(app.texts().join("\n")).toContain("72%");
});

test("usage button omits percent when nothing is known", async () => {
  const app = await open("./tests/test-usage-no-percent.tsx");
  await app.waitFor("id:top-bar-usage");
  expect(app.shows("id:top-bar-usage-percent")).toBe(false);
  expect(app.texts().join("\n")).toContain("Usage");
});

test("usage button hides with no snapshots and no providers", async () => {
  const app = await open("./tests/test-usage-hidden.tsx");
  await app.waitFor("id:top-bar");
  expect(app.shows("id:top-bar-usage")).toBe(false);
});

test("usage popover shows windows, unknown, unavailable, and no reading", async () => {
  const app = await open("./tests/test-usage-popover.tsx");
  await app.waitFor("id:top-bar-usage");
  await app.press("id:top-bar-usage");
  await app.waitFor("id:top-bar-usage-popover");
  const texts = app.texts().join("\n");
  expect(texts).toContain("Usage & limits");
  expect(texts).toContain("Claude");
  expect(texts).toContain("5-hour");
  expect(texts).toContain("72%");
  expect(texts).toContain("Weekly");
  expect(texts).toContain("41%");
  expect(texts).toContain("Weekly · Opus");
  expect(texts).toContain("unknown");
  expect(texts).toContain("Extra usage");
  expect(texts).toContain("Disabled by your organization");
  expect(texts).toContain("Cursor");
  expect(texts).toContain("No usage reading yet");
  await app.keyboard.press("escape");
  await app.waitFor("id:top-bar-usage-popover", { state: "gone" });
});

test("usage warn style at 80 percent or warning status", async () => {
  const app = await open("./tests/test-usage-warn.tsx");
  await app.waitFor("id:top-bar-usage");
  await app.press("id:top-bar-usage");
  await app.waitFor("id:top-bar-usage-popover");
  expect(app.texts().join("\n")).toContain("84%");
  expect(
    app.shows("id:top-bar-usage-text-claude:plan:five_hour"),
  ).toBe(true);
});

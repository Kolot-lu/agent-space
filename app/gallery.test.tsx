import { expect, open, test } from "nsh/test";

test("gallery renders primitives", async () => {
  const app = await open("./tests/test-gallery.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  const texts = app.texts().map((t) => String(t));
  expect(texts).toContain("UI gallery");
  expect(texts).toContain("PROVIDERS");
  expect(texts).toContain("Claude Code");
  expect(texts).toContain("Coming soon");
  expect(texts).toContain("BUTTON");
  expect(texts).toContain("Running");
  expect(texts).toContain("No projects yet");
  expect(app.shows("id:gallery-mark")).toBe(true);
  expect(app.shows("id:gallery-icon-activity")).toBe(true);
  expect(app.shows("id:gallery-badge-running-icon")).toBe(true);
});

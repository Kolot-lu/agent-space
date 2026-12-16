import { expect, open, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("assistant reply context menu offers Copy message and copies Markdown", async () => {
  const app = await openHarness("./tests/test-feed-markdown.tsx", {
    width: 720,
    height: 900,
  });
  await app.waitFor("id:activity-reply-2");
  await app.waitUntil(() =>
    screenTexts(app).some((t) => t.includes("What's in the folder")),
  );
  await app.rightClick("id:activity-reply-2");
  const menu = app.menu();
  expect(menu).not.toBeNull();
  const labels = (menu ?? []).map((entry) => entry.label);
  expect(labels).toContain("Copy");
  expect(labels).toContain("Copy message");
  expect(labels).toContain("Select all");
  await app.chooseMenuItem("Copy message");
  const clip = app.clipboard() ?? "";
  expect(clip.includes("## What's in the folder")).toBe(true);
  expect(clip.includes("**Nortantis**")).toBe(true);
  expect(clip.includes("| Role | Owns | Notes |")).toBe(true);
});

test("user bubble and tool row expose Copy message with the right body", async () => {
  const app = await open("./tests/test-feed-polish.tsx", {
    platform: "macos",
    width: 720,
    height: 900,
  });
  await app.waitFor("id:feed-polish-root");
  await app.waitUntil(() =>
    screenTexts(app).some((t) => t.includes("Waiting for your approval")),
  );

  await app.rightClick("id:activity-user-2");
  expect((app.menu() ?? []).map((e) => e.label)).toContain("Copy message");
  await app.chooseMenuItem("Copy message");
  expect(app.clipboard()).toContain("Please fix the checkout total");

  await app.rightClick("id:activity-tool-4");
  expect((app.menu() ?? []).map((e) => e.label)).toContain("Copy message");
  await app.chooseMenuItem("Copy message");
  const toolClip = app.clipboard() ?? "";
  expect(toolClip.includes("total 48")).toBe(true);
  expect(toolClip.includes("Show all")).toBe(false);
});

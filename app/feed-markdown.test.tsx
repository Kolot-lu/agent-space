import { expect, open, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("assistant Markdown reply renders as TextView parts, not raw markers", async () => {
  const app = await openHarness("./tests/test-feed-markdown.tsx", {
    width: 720,
    height: 900,
  });
  await app.waitFor("id:feed-markdown-root");
  await app.waitFor("id:activity-reply-2");
  await app.waitUntil(() =>
    screenTexts(app).some((t) => t.includes("What's in the folder")),
  );
  const texts = screenTexts(app);
  const joined = texts.join("\n");
  expect(joined.includes("What's in the folder")).toBe(true);
  expect(joined.includes("Nortantis")).toBe(true);
  expect(joined.includes("MapCreatorTest")).toBe(true);
  expect(joined.includes("first item")).toBe(true);
  expect(joined.includes("export const answer = 42")).toBe(true);
  expect(joined.includes("Role")).toBe(true);
  expect(joined.includes("Owns")).toBe(true);
  expect(joined.includes("UI")).toBe(true);
  expect(joined.includes("Feed")).toBe(true);
  expect(joined.includes("## ")).toBe(false);
  expect(joined.includes("|---|")).toBe(false);
  expect(joined.includes("| Role |")).toBe(false);
  expect(joined.includes("```")).toBe(false);
});

test("streamed assistant reply updates one row in place", async () => {
  const app = await open("./tests/test-feed-markdown.tsx", {
    platform: "macos",
    width: 720,
    height: 900,
  });
  await app.waitFor("id:activity-reply-4");
  await app.waitUntil(() => screenTexts(app).some((t) => t.includes("Streaming")));
  const beforeIds = app
    .texts()
    .map(String)
    .filter((t) => t.length > 0);
  expect(beforeIds.some((t) => t.includes("Streaming"))).toBe(true);

  await app.press("id:feed-markdown-append");
  await app.waitUntil(() =>
    screenTexts(app).some((t) => t.includes("bold") && t.includes("more")),
  );
  const after = screenTexts(app);
  expect(after.some((t) => t.includes("more"))).toBe(true);
  expect(after.filter((t) => t.includes("What's in the folder")).length).toBeLessThanOrEqual(
    2,
  );
  await app.waitFor("id:activity-reply-4");
});

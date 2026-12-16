import { expect, open, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("feed transcript groups chunks and opens at the latest message", async () => {
  const app = await openHarness("./tests/test-feed-transcript.tsx", {
    width: 720,
    height: 900,
  });
  await app.waitFor("id:feed-transcript-log");
  await app.waitUntil(() => screenTexts(app).some((t) => t.includes("Second turn")));
  const texts = screenTexts(app);
  expect(texts.some((t) => t.includes("Second turn: ready when you are."))).toBe(true);
  expect(texts.some((t) => t.includes("Read FeedWorking.dc.html"))).toBe(true);
  expect(texts.some((t) => t.includes("design ok") || t === "ok")).toBe(true);
  expect(texts.some((t) => t.includes("usage"))).toBe(false);
  expect(texts.some((t) => t.includes("Turn finished"))).toBe(false);
  const joined = texts.join("\n");
  expect(joined.includes("Here is the plan")).toBe(true);
  expect(joined.includes("Col")).toBe(true);
  expect(joined.includes("Val")).toBe(true);
  expect(joined.includes("first")).toBe(true);
  expect(joined.includes("| Col | Val |")).toBe(false);
  const secondAt = texts.findIndex((t) => t.includes("Second turn"));
  const firstAt = texts.findIndex((t) => t.includes("Here is the plan"));
  expect(secondAt).toBeGreaterThan(firstAt);
});

test("recycled rows keep their own text after scroll and append", async () => {
  const app = await open("./tests/test-feed-recycling.tsx", {
    platform: "macos",
    width: 400,
    height: 220,
  });
  await app.waitFor("id:recycle-log");
  await app.waitUntil(() => screenTexts(app).some((t) => t.includes("row-200-body")));
  expect(screenTexts(app).some((t) => t.includes("row-200-body"))).toBe(true);

  await app.scroll("id:recycle-log", -2500);
  await app.waitUntil(() => screenTexts(app).some((t) => /^row-\d+-body$/.test(t)));
  const afterScrollUp = screenTexts(app).filter((t) => /^row-\d+-body$/.test(t));
  expect(afterScrollUp.length).toBeGreaterThan(0);
  for (const text of afterScrollUp) {
    expect(/^row-\d+-body$/.test(text)).toBe(true);
  }

  await app.press("id:recycle-append");
  for (let i = 0; i < 6; i += 1) {
    await app.scroll("id:recycle-log", 900);
    if (screenTexts(app).some((t) => t.includes("row-200-body+chunk"))) {
      break;
    }
  }
  await app.waitUntil(() => screenTexts(app).some((t) => t.includes("row-200-body+chunk")));
  const after = screenTexts(app);
  expect(after.some((t) => t === "row-200-body+chunk")).toBe(true);
  for (const text of after) {
    if (!text.startsWith("row-")) {
      continue;
    }
    expect(/^row-\d+-body(\+chunk)?$/.test(text)).toBe(true);
  }
});

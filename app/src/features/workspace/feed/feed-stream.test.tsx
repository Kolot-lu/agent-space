import { expect, test } from "nsh/test";
import { openFeedHarness, texts } from "./feed-test-support";

test("streamed coordinator chunks stay visible through turn end", async () => {
  const app = await openFeedHarness("./feed-stream-harness-entry.tsx", "Please add catalog search.");
  await app.press("id:feed-stream-harness-stream");
  await app.waitUntil(() =>
    texts(app).some((text) => text.includes("backend will add catalog search")),
  );
  const mid = texts(app).join("\n");
  expect(mid.includes("Please add catalog search.")).toBe(true);
  expect(mid.includes("chunk-23")).toBe(true);
  await app.press("id:feed-stream-harness-finish");
  await app.waitUntil(() =>
    texts(app).some((text) => text.includes("Catalog search is underway.")),
  );
  const end = texts(app).join("\n");
  expect(end.includes("Please add catalog search.")).toBe(true);
  expect(end.includes("backend will add catalog search")).toBe(true);
  expect(end.includes("chunk-23")).toBe(true);
});

/**
 * Interaction coverage for Memory semantic-search states.
 */
import { expect, open, test } from "nsh/test";

function joined(app: { texts: () => readonly unknown[] }): string {
  return app.texts().map((item) => String(item)).join("\n");
}

function commandLog(app: { texts: () => readonly unknown[] }): string {
  return joined(app);
}

const SIZE = { platform: "macos" as const, width: 1280, height: 900 };

test("Memory card states render from a fake daemon", async () => {
  const off = await open("./tests/test-memory-off.tsx", SIZE);
  await off.waitFor("id:memory-sem-card");
  expect(joined(off)).toContain("Semantic search is off");
  expect(joined(off)).toContain("Downloads a local model (1.2 GB) once");
  expect(joined(off)).toContain("Keyword only");
  expect(joined(off)).toContain("3,100");
  expect(joined(off)).toContain("18,420");
  expect(off.shows("id:memory-sem-turn-on")).toBe(true);

  const downloading = await open("./tests/test-memory-downloading.tsx", SIZE);
  await downloading.waitFor("id:memory-sem-progress");
  expect(joined(downloading)).toContain("Downloading the search model");
  expect(joined(downloading)).toContain(
    "Cancel turns semantic search off; agents keep using keyword search.",
  );
  expect(joined(downloading)).toContain("611 MB of 1.2 GB");

  const indexing = await open("./tests/test-memory-indexing.tsx", SIZE);
  await indexing.waitFor("id:memory-sem-progress");
  expect(joined(indexing)).toContain("Model ready · indexing shop-api");
  expect(joined(indexing)).toContain("Embedding 4,210 of 12,800 chunks");
  expect(joined(indexing)).toContain("Keyword (meaning partly ready)");

  expect(joined(indexing)).toContain("throttled");

  const fast = await open("./tests/test-memory-indexing-fast.tsx", SIZE);
  await fast.waitFor("id:memory-sem-pace");
  expect(joined(fast)).toContain("fast — machine idle");

  const paused = await open("./tests/test-memory-paused.tsx", SIZE);
  await paused.waitFor("id:memory-sem-paused-chip");
  expect(joined(paused)).toContain("indexing paused");
  expect(joined(paused)).toContain("Paused · on battery");
  expect(joined(paused)).toContain("plug in");

  const ready = await open("./tests/test-memory-ready.tsx", SIZE);
  await ready.waitFor("id:memory-sem-turn-off");
  expect(joined(ready)).toContain("Semantic search is on");
  expect(joined(ready)).toContain("Meaning + keyword");
  expect(joined(ready)).toContain("4 min ago");

  const failed = await open("./tests/test-memory-failed.tsx", SIZE);
  await failed.waitFor("id:memory-sem-retry");
  expect(joined(failed)).toContain("Download failed: network unreachable");
  expect(joined(failed)).toContain("Retry starts the download again.");
});

test("Turn on opens confirm with model size, location and disk free", async () => {
  const app = await open("./tests/test-memory-off.tsx", SIZE);
  await app.waitFor("id:memory-sem-turn-on");
  await app.press("id:memory-sem-turn-on");
  await app.waitFor("id:memory-sem-confirm");
  const texts = joined(app);
  expect(texts).toContain("Turn on semantic search?");
  expect(texts).toContain("1.2 GB, once");
  expect(texts).toContain("/tmp/kas-models");
  expect(texts).toContain("61 GB");
  await app.press("id:memory-sem-confirm-start");
  await app.waitUntil(() => commandLog(app).includes("set_semantic_search"));
  expect(commandLog(app)).toContain('"enabled":true');
  await app.waitFor("id:memory-sem-cancel");
});

test("Cancel, Retry and Turn off send set_semantic_search", async () => {
  const downloading = await open("./tests/test-memory-downloading.tsx", SIZE);
  await downloading.waitFor("id:memory-sem-cancel");
  await downloading.press("id:memory-sem-cancel");
  await downloading.waitUntil(() =>
    commandLog(downloading).includes('"enabled":false'),
  );
  await downloading.waitFor("id:memory-sem-turn-on");
  expect(joined(downloading)).not.toContain("deleted");
  expect(downloading.shows("id:memory-sem-progress")).toBe(false);

  const failed = await open("./tests/test-memory-failed.tsx", SIZE);
  await failed.waitFor("id:memory-sem-retry");
  await failed.press("id:memory-sem-retry");
  await failed.waitUntil(() => commandLog(failed).includes('"enabled":true'));

  const ready = await open("./tests/test-memory-ready.tsx", SIZE);
  await ready.waitFor("id:memory-sem-turn-off");
  await ready.press("id:memory-sem-turn-off");
  await ready.waitFor("id:memory-sem-kept");
  expect(joined(ready)).toContain("The model is kept");
  expect(commandLog(ready)).toContain('"enabled":false');
});

test("MemoryIndexProgress updates the embedding count", async () => {
  const app = await open("./tests/test-memory-progress.tsx", SIZE);
  await app.waitFor("id:memory-sem-bar-text");
  expect(joined(app)).toContain("Embedding 4,210 of 12,800 chunks");
  await app.press("id:memory-push-progress");
  await app.waitUntil(() =>
    joined(app).includes("Embedding 5,000 of 12,800 chunks"),
  );
});

test("SemanticSearchChanged updates download progress", async () => {
  const app = await open("./tests/test-memory-download-progress.tsx", SIZE);
  await app.waitFor("id:memory-sem-bar-text");
  expect(joined(app)).toContain("611 MB of 1.2 GB");
  await app.press("id:memory-push-download");
  await app.waitUntil(() => joined(app).includes("743 MB of 1.2 GB"));
});

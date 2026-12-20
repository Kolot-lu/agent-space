/**
 * Settings › Data semantic-search row.
 */
import { expect, open, test } from "nsh/test";

function joined(app: { texts: () => readonly unknown[] }): string {
  return app.texts().map((item) => String(item)).join("\n");
}

const SIZE = { platform: "macos" as const, width: 1440, height: 900 };

test("Data row shows Off and Downloading, and hides the index link without a project", async () => {
  const off = await open("./tests/test-data-sem-off.tsx", SIZE);
  await off.waitFor("id:data-sem-row");
  expect(joined(off)).toContain("Semantic search:");
  expect(joined(off)).toContain("Off");
  expect(joined(off)).toContain("A local model (1.2 GB)");
  expect(off.shows("id:data-sem-index-link")).toBe(true);
  expect(joined(off)).toContain("Open project index");

  const downloading = await open("./tests/test-data-sem-downloading.tsx", SIZE);
  await downloading.waitFor("id:data-sem-bar");
  expect(joined(downloading)).toContain("Downloading 51 %");

  const none = await open("./tests/test-data-sem-noproject.tsx", SIZE);
  await none.waitFor("id:data-sem-row");
  expect(none.shows("id:data-sem-index-link")).toBe(false);
});

test("turning the Data switch on opens the same confirm dialog", async () => {
  const app = await open("./tests/test-data-sem-off.tsx", SIZE);
  await app.waitFor("id:data-sem-switch");
  await app.press("id:data-sem-switch");
  await app.waitFor("id:memory-sem-confirm");
  expect(joined(app)).toContain("1.2 GB, once");
  expect(joined(app)).toContain("61 GB");
});

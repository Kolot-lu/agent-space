import { expect, open, test } from "nsh/test";

const WINDOW = { platform: "macos", width: 1100, height: 800 } as const;

test("a card without the adapter offers the download and its size", async () => {
  const app = await open("./adapter-card-harness.tsx", WINDOW);
  await app.waitFor("id:chosen-adapter");
  const texts = app.texts().map((item) => String(item));
  expect(texts.some((text) => text.includes("Download adapter (231 MB)"))).toBe(true);
  expect(texts.some((text) => text.includes("Use it and download the adapter"))).toBe(true);
  expect(texts.some((text) => text.includes("a 231 MB download"))).toBe(true);
  expect(app.shows("id:chosen-fix")).toBe(false);
});

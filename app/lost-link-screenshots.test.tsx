/**
 * Not-connected Feed. Set `KAS_SCREENSHOT_DIR` to save PNGs.
 */
import process from "process";
import { open, test } from "nsh/test";

const DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

for (const colorScheme of ["light", "dark"] as const) {
  test(`screenshot of the not-connected Feed, ${colorScheme}`, async () => {
    if (DIR === "") {
      return;
    }
    const app = await open("./tests/test-lost-link.tsx", {
      platform: "macos",
      width: 1280,
      height: 860,
      colorScheme,
    });
    await app.waitFor("id:feed-composer");
    const shows = (part: string) => app.texts().map(String).some((t) => t.includes(part));
    await app.waitUntil(() => shows("shop-api prompt 3 of 3") && shows("shop-api step 3 of 40"));
    await app.press("id:link-cut");
    await app.type("id:feed-composer", "Ship the checkout fix first");
    await app.waitUntil(() => shows("is not connected"));
    await app.screenshot(`${DIR}/not-connected-feed-${colorScheme}.png`);
  });
}

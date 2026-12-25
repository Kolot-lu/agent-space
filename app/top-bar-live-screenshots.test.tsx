/**
 * The top bar follows live RAM / CPU values; shots before and after a sample.
 * Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs; unset → only the checks run.
 */
import process from "process";
import { expect, open, test } from "nsh/test";
import { appTexts } from "./src/features/questions/question-test-texts";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

for (const scheme of ["light", "dark"] as const) {
  test(`top bar gauges follow new samples, ${scheme}`, async () => {
    const app = await open("./tests/top-bar-live-harness.tsx", {
      platform: "macos",
      width: 1280,
      height: 400,
      colorScheme: scheme,
    });
    await app.waitFor("id:top-bar-ram-value");
    expect(appTexts(app).join("\n")).toContain("42%");
    if (SCREENSHOT_DIR !== "") {
      await app.screenshot(`${SCREENSHOT_DIR}/top-bar-live-before-${scheme}.png`);
    }
    await app.press("id:sample-next");
    await app.waitUntil(() => appTexts(app).join("\n").includes("88%"));
    expect(appTexts(app).join("\n")).toContain("73%");
    if (SCREENSHOT_DIR !== "") {
      await app.screenshot(`${SCREENSHOT_DIR}/top-bar-live-after-${scheme}.png`);
    }
  });
}

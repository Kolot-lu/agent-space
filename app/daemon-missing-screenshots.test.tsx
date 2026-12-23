/**
 * Visual review shots. Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs
 * (`KAS_SCREENSHOT_DIR=… nsh test daemon-missing-screenshots.test.tsx --target macos`); unset → skipped.
 */
import process from "process";
import { expect, open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("daemon missing screen in light and dark", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-daemon-missing.tsx", {
      platform: "macos",
      width: 1100,
      height: 720,
      colorScheme: scheme,
    });
    await app.waitFor("id:daemon-missing");
    expect(app.shows("id:daemon-missing-command")).toBe(true);
    try {
      await app.screenshot(`${SCREENSHOT_DIR}/daemon-missing-${scheme}.png`);
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      if (message.includes("real platform")) {
        return;
      }
      throw error;
    }
  }
});

/**
 * Review shots: the chat stream follows the theme (light page, dark terminal output only).
 * Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("coordinator activity stream in light and dark", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-workspace-activity.tsx", {
      platform: "macos",
      width: 1100,
      height: 720,
      colorScheme: scheme,
    });
    await app.waitFor("id:activity-push-early");
    await app.press("id:activity-push-early");
    await app.waitUntil(() =>
      app.texts().map(String).some((t) => t.includes("live-before-history")),
    );
    try {
      await app.screenshot(`${SCREENSHOT_DIR}/coordinator-stream-${scheme}.png`);
    } catch (error) {
      if (!String(error).includes("real platform")) {
        throw error;
      }
      return;
    }
  }
});

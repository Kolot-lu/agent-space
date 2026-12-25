/**
 * Review shots: the Rules "Last coordinator batch" strip with Undo, light and dark.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();
const SCHEMES = ["light", "dark"] as const;

test("screenshots of the coordinator batch undo strip", async () => {
  if (DIR === "") {
    return;
  }
  for (const scheme of SCHEMES) {
    const app = await open("./tests/test-rules-batch.tsx", {
      platform: "macos",
      width: 1440,
      height: 900,
      colorScheme: scheme,
    });
    await app.waitFor("id:rules-batch-undo");
    try {
      await app.screenshot(`${DIR}/rules-batch-undo-${scheme}.png`);
    } catch (error) {
      if (String(error).includes("real platform")) {
        return;
      }
      throw error;
    }
    await app.press("id:rules-batch-undo");
    await app.waitFor("id:rules-batch-notice");
    await app.screenshot(`${DIR}/rules-batch-undone-${scheme}.png`);
  }
});

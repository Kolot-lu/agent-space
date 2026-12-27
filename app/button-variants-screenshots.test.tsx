/**
 * Visual review shots of the button variants.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("screenshots of the button variants light and dark", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-button-variants.tsx", {
      platform: "macos",
      width: 340,
      height: 280,
      colorScheme: scheme,
    });
    await app.waitFor("id:button-variants");
    await app.screenshot(`${SCREENSHOT_DIR}/button-variants-${scheme}.png`);
  }
});

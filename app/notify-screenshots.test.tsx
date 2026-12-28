/**
 * The offer to turn notifications on. Set `KAS_SCREENSHOT_DIR` to save PNGs.
 */
import process from "process";
import { open, test } from "nsh/test";

const DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

for (const colorScheme of ["light", "dark"] as const) {
  test(`screenshot of the notifications hint, ${colorScheme}`, async () => {
    if (DIR === "") {
      return;
    }
    const app = await open("./tests/test-notify-default.tsx", {
      platform: "macos",
      width: 1280,
      height: 860,
      colorScheme,
    });
    await app.waitFor("id:notify-hint");
    await app.screenshot(`${DIR}/notify-hint-${colorScheme}.png`);
  });
}

/**
 * Notifications shots. Set `KAS_SCREENSHOT_DIR` to save PNGs.
 */
import process from "process";
import { open, test } from "nsh/test";

const DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("screenshots of Settings → Notifications", async () => {
  if (DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    for (const mode of ["granted", "denied"] as const) {
      const app = await open(`./harness-${mode}.tsx`, {
        platform: "macos",
        width: 1280,
        height: 900,
        colorScheme: scheme,
      });
      await app.waitFor("id:notifications-settings");
      await app.waitFor("id:notify-events");
      await app.screenshot(`${DIR}/notifications-${mode}-${scheme}.png`);
    }
  }
});

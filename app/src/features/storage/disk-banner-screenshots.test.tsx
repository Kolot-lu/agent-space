/**
 * Disk banner review shots. Set `KAS_SCREENSHOT_DIR` and run with `--target macos`.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();
const VIEWS = [
  ["pause", "../../../tests/test-storage-banner-pause.tsx"],
  ["warn", "../../../tests/test-storage-banner-warn.tsx"],
] as const;

test("screenshots of the disk banner, light and dark", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const [name, entry] of VIEWS) {
    for (const colorScheme of ["light", "dark"] as const) {
      const app = await open(entry, {
        platform: "macos",
        width: 1100,
        height: 700,
        colorScheme,
      });
      await app.waitFor("id:storage-disk-banner");
      await app.screenshot(`${SCREENSHOT_DIR}/banner-${name}-${colorScheme}.png`);
    }
  }
});

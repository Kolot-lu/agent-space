/**
 * Visual review shots of the light lane switch and badge.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

const SHOTS = [
  { file: "./tests/test-resources-personal.tsx", wait: "id:resources-light-lane", name: "switch", height: 1600 },
  { file: "./tests/test-light-lane.tsx", wait: "id:light-lane", name: "badge", height: 720 },
];

test("screenshots of the light lane switch and badge light and dark", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    for (const shot of SHOTS) {
      const app = await open(shot.file, {
        platform: "macos",
        width: 1000,
        height: shot.height,
        colorScheme: scheme,
      });
      await app.waitFor(shot.wait);
      await app.screenshot(`${SCREENSHOT_DIR}/light-lane-${shot.name}-${scheme}.png`);
    }
  }
});

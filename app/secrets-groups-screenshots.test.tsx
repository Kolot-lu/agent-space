/**
 * Visual review: secrets accordion and the import dialog with many keys.
 * Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

for (const scheme of ["light", "dark"] as const) {
  test(`screenshots of the secrets groups and import, ${scheme}`, async () => {
    if (SCREENSHOT_DIR === "") {
      return;
    }
    const app = await open("./tests/secrets-many-harness.tsx", {
      platform: "macos",
      width: 1280,
      height: 900,
      colorScheme: scheme,
    });
    await app.waitFor("id:secrets-screen");
    await app.waitFor("id:secrets-group-toggle-backend-staging");
    await app.screenshot(`${SCREENSHOT_DIR}/secrets-groups-collapsed-${scheme}.png`);
    await app.press("id:secrets-group-toggle-backend-staging");
    await app.waitFor("id:secrets-row-EXAMPLE_KEY_01");
    await app.screenshot(`${SCREENSHOT_DIR}/secrets-groups-expanded-${scheme}.png`);
    await app.press("id:secrets-import-open");
    await app.waitFor("id:secrets-import-keys");
    await app.screenshot(`${SCREENSHOT_DIR}/secrets-import-145-keys-${scheme}.png`);
  });
}

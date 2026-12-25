/**
 * Project General after "Onboard this project": the card stays, the panel opens below.
 * Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

for (const scheme of ["light", "dark"] as const) {
  test(`screenshots of Project General onboarding, ${scheme}`, async () => {
    if (SCREENSHOT_DIR === "") {
      return;
    }
    const start = await open("./tests/project-general-onboard.tsx", {
      platform: "macos",
      width: 1180,
      height: 1100,
      colorScheme: scheme,
    });
    await start.waitFor("id:project-onboard-start");
    await start.screenshot(`${SCREENSHOT_DIR}/project-general-before-${scheme}.png`);
    await start.press("id:project-onboard-start");
    await start.waitFor("id:onboarding-start");
    await start.screenshot(`${SCREENSHOT_DIR}/project-general-onboard-start-${scheme}.png`);

    const last = await open("./tests/project-general-onboard-last.tsx", {
      platform: "macos",
      width: 1180,
      height: 1100,
      colorScheme: scheme,
    });
    await last.waitFor("id:project-onboard-start");
    await last.press("id:project-onboard-start");
    await last.waitFor("id:onboarding-run-again");
    await last.screenshot(`${SCREENSHOT_DIR}/project-general-onboard-result-${scheme}.png`);
  });
}

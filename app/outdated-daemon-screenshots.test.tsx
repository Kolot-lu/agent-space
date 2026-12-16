/**
 * Visual review shots for the outdated-daemon banner and confirm sheet.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { expect, open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

async function takeOrSkip(shot: () => Promise<unknown>): Promise<"taken" | "skipped"> {
  try {
    await shot();
    return "taken";
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (message.includes("real platform")) {
      return "skipped";
    }
    throw error;
  }
}

test("screenshots of outdated daemon banner and confirmation sheet", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-outdated-daemon.tsx", {
      platform: "macos",
      width: 1100,
      height: 800,
      colorScheme: scheme,
    });
    await app.waitFor("id:outdated-daemon-banner");
    expect(app.shows("id:outdated-daemon-banner-title")).toBe(true);
    const banner = await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/outdated-daemon-banner-${scheme}.png`),
    );
    if (banner === "skipped") {
      return;
    }
    await app.press("id:outdated-daemon-restart-now");
    await app.waitFor("id:outdated-daemon-confirm");
    await takeOrSkip(() =>
      app.screenshot(
        `${SCREENSHOT_DIR}/outdated-daemon-confirm-${scheme}.png`,
      ),
    );
  }
});

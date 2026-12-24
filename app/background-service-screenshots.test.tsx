/**
 * Visual review shots for the background service: top bar status, Settings card, quit dialog.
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

test("screenshots of the background status, the Settings card and the quit dialog", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const options = { platform: "macos", width: 1100, height: 720, colorScheme: scheme } as const;
    const app = await open("./tests/test-background-background.tsx", options);
    await app.waitFor("id:background-status");
    const card = await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/background-running-${scheme}.png`),
    );
    if (card === "skipped") {
      return;
    }
    await app.press("id:background-service-stop");
    await app.waitFor("id:background-service-confirm");
    await app.screenshot(`${SCREENSHOT_DIR}/stop-service-confirm-${scheme}.png`);

    const quit = await open("./tests/test-background-quit.tsx", options);
    await quit.waitFor("id:quit-dialog");
    await quit.screenshot(`${SCREENSHOT_DIR}/quit-dialog-${scheme}.png`);

    const stopped = await open("./tests/test-background-stopped.tsx", options);
    await stopped.waitFor("id:background-start");
    expect(stopped.shows("id:background-service-start")).toBe(true);
    await stopped.screenshot(`${SCREENSHOT_DIR}/background-stopped-${scheme}.png`);
  }
});

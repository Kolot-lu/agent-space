/**
 * Visual review: General settings before / after coordinator identity / after Undo.
 * Set `KAS_SCREENSHOT_DIR` (e.g. workspace `review/project-live-identity`) to save PNGs.
 */
import process from "process";
import { expect, open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

async function takeOrSkip(
  shot: () => Promise<unknown>,
): Promise<"taken" | "skipped"> {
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

test("screenshots of live coordinator identity before, after change, after undo", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-project-live-identity.tsx", {
      platform: "macos",
      width: 1100,
      height: 900,
      colorScheme: scheme,
    });
    await app.waitFor("id:project-general-root");
    expect(app.shows("id:project-general-icon-preview-monogram")).toBe(true);
    const before = await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/general-before-${scheme}.png`),
    );
    if (before === "skipped") {
      return;
    }

    await app.press("id:live-fire-coordinator");
    await app.waitFor("id:project-general-icon-preview-emoji");
    expect(app.shows("id:project-general-icon-coordinator")).toBe(true);
    await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/general-after-change-${scheme}.png`),
    );

    await app.press("id:project-general-icon-coordinator-undo");
    await app.waitFor("id:project-general-icon-preview-monogram");
    await app.waitFor("id:project-general-restored");
    await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/general-after-undo-${scheme}.png`),
    );
  }
});

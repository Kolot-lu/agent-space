/**
 * Visual review shots for Project settings → General.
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

test("screenshots of Project General settings", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-project-general.tsx", {
      platform: "macos",
      width: 1100,
      height: 900,
      colorScheme: scheme,
    });
    await app.waitFor("id:project-general-root");
    const first = await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/general-emoji-${scheme}.png`),
    );
    if (first === "skipped") {
      return;
    }
    expect(app.shows("id:project-general-emoji")).toBe(true);
    await app.screenshot(`${SCREENSHOT_DIR}/general-emoji-picker-${scheme}.png`);
  }

  for (const scheme of ["light", "dark"] as const) {
    const marked = await open("./tests/test-project-general.tsx", {
      platform: "macos",
      width: 1100,
      height: 900,
      colorScheme: scheme,
    });
    await marked.waitFor("id:project-general-root");
    await marked.press("id:general-fire-coordinator");
    await marked.waitFor("id:project-general-name-coordinator");
    await takeOrSkip(() =>
      marked.screenshot(`${SCREENSHOT_DIR}/general-coordinator-undo-${scheme}.png`),
    );
  }

  for (const scheme of ["light", "dark"] as const) {
    const image = await open("./tests/test-project-general-image.tsx", {
      platform: "macos",
      width: 1100,
      height: 900,
      colorScheme: scheme,
    });
    await image.waitFor("id:project-general-root");
    await image.waitFor("id:project-general-icon-image-loaded");
    await takeOrSkip(() =>
      image.screenshot(`${SCREENSHOT_DIR}/general-image-${scheme}.png`),
    );
  }
});

/**
 * Visual review shots for Project settings → Remove project.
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

test("screenshots of Remove project section and confirmation sheet", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-project-general.tsx", {
      platform: "macos",
      width: 1100,
      height: 1000,
      colorScheme: scheme,
    });
    await app.waitFor("id:project-general-root");
    await app.waitFor("id:remove-project-section");
    const section = await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/remove-project-section-${scheme}.png`),
    );
    if (section === "skipped") {
      return;
    }
    await app.press("id:remove-project-open");
    await app.waitFor("id:remove-project-sheet");
    expect(app.shows("id:remove-project-sheet-title")).toBe(true);
    await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/remove-project-sheet-${scheme}.png`),
    );
  }
});

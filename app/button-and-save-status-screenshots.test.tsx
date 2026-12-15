/**
 * Visual review shots for button states, the New project footer and the General save status.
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

test("screenshots of button gallery, new project footer, and General Saved", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  for (const scheme of ["light", "dark"] as const) {
    const gallery = await open("./tests/test-gallery.tsx", {
      platform: "macos",
      width: 900,
      height: 700,
      colorScheme: scheme,
    });
    await gallery.waitFor("id:gallery-btn-primary");
    const first = await takeOrSkip(() =>
      gallery.screenshot(`${SCREENSHOT_DIR}/buttons-${scheme}.png`),
    );
    if (first === "skipped") {
      return;
    }
  }

  for (const scheme of ["light", "dark"] as const) {
    const sheet = await open("./tests/test-create-sheet-git.tsx", {
      platform: "macos",
      width: 800,
      height: 1000,
      colorScheme: scheme,
    });
    await sheet.waitFor("id:projects-create-submit");
    await takeOrSkip(() =>
      sheet.screenshot(`${SCREENSHOT_DIR}/new-project-footer-${scheme}.png`),
    );
  }

  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-project-general.tsx", {
      platform: "macos",
      width: 1100,
      height: 900,
      colorScheme: scheme,
    });
    await app.waitFor("id:project-general-root");
    await app.clear("id:project-general-name");
    await app.type("id:project-general-name", "shop");
    // Debounced autosave (~700 ms) should surface Saved without needing blur.
    await app.waitFor("id:project-general-save-saved", { timeout: 5_000 });
    expect(app.shows("id:project-general-icon-preview")).toBe(true);
    await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/general-saved-emoji-${scheme}.png`),
    );
  }
});

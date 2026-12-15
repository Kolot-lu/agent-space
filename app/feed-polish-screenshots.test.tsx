/**
 * Visual review shots for Feed polish and the duplicate-folder New project sheet.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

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

test("screenshots of Feed polish light and dark", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-feed-polish.tsx", {
      platform: "macos",
      width: 720,
      height: 900,
      colorScheme: scheme,
    });
    await app.waitFor("id:feed-polish-root");
    await app.waitUntil(() =>
      app
        .texts()
        .map(String)
        .some((t) => t.includes("Waiting for your approval")),
    );
    const result = await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/feed-polish-${scheme}.png`),
    );
    if (result === "skipped") {
      return;
    }
  }
});

test("screenshots of New project duplicate folder light and dark", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-create-sheet-duplicate.tsx", {
      platform: "macos",
      width: 800,
      height: 700,
      colorScheme: scheme,
    });
    await app.waitFor("id:projects-create-duplicate");
    const result = await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/new-project-duplicate-${scheme}.png`),
    );
    if (result === "skipped") {
      return;
    }
  }
});

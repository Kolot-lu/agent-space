/**
 * Visual review shots for agent waiting lines.
 * Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs; unset → skipped.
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

test("screenshots of agent waiting lines light and dark", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-agent-waiting.tsx", {
      platform: "macos",
      width: 1100,
      height: 700,
      colorScheme: scheme,
    });
    await app.waitFor("id:workspace-detail-waiting");
    const result = await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/agent-waiting-${scheme}.png`),
    );
    if (result === "skipped") {
      return;
    }
  }
});

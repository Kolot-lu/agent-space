/**
 * Visual review shots of the sidebar with an agent in every state.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("screenshots of every agent state in the sidebar light and dark", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-agent-states.tsx", {
      platform: "macos",
      width: 420,
      height: 720,
      colorScheme: scheme,
    });
    await app.waitFor("id:agent-states");
    await app.screenshot(`${SCREENSHOT_DIR}/agent-states-${scheme}.png`);
  }
});

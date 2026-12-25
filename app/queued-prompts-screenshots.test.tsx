/**
 * Queued messages above the chat composer. Set `KAS_SCREENSHOT_DIR` and run with `--target macos`.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("screenshots of queued messages while working and after Stop", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    for (const state of ["working", "idle"] as const) {
      const app = await open(`./tests/test-queued-prompts-${state}.tsx`, {
        platform: "macos",
        width: 760,
        height: 420,
        colorScheme: scheme,
      });
      await app.waitFor("id:workspace-send-input-queue-item-2");
      await app.screenshot(`${SCREENSHOT_DIR}/queued-${state}-${scheme}.png`);
    }
  }
});

test("screenshots of the note after a message reached the running turn", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-queued-prompts-notice.tsx", {
      platform: "macos",
      width: 760,
      height: 240,
      colorScheme: scheme,
    });
    await app.waitFor("id:notice-composer-notice");
    await app.screenshot(`${SCREENSHOT_DIR}/steered-notice-${scheme}.png`);
  }
});

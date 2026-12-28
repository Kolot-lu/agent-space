/**
 * Visual review shots of "Needs you".
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("screenshots of the Needs you list light and dark", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./src/features/workspace/feed/feed-harness-questions.tsx", {
      platform: "macos",
      width: 1100,
      height: 900,
      colorScheme: scheme,
    });
    await app.waitFor("id:needs-you-list");
    await app.screenshot(`${SCREENSHOT_DIR}/needs-you-feed-${scheme}.png`);
    const narrow = await open("./src/features/workspace/feed/feed-harness-questions.tsx", {
      platform: "macos",
      width: 800,
      height: 600,
      colorScheme: scheme,
    });
    await narrow.waitFor("id:needs-you-list");
    await narrow.screenshot(`${SCREENSHOT_DIR}/needs-you-narrow-${scheme}.png`);
    const list = await open("./tests/test-needs-you.tsx", {
      platform: "macos",
      width: 300,
      height: 1500,
      colorScheme: scheme,
    });
    await list.waitFor("id:needs-you-question-q-new");
    await list.press("id:needs-you-answer-q-new");
    await list.waitFor("id:question-dialog");
    await list.press("id:question-option-0-0");
    await list.screenshot(`${SCREENSHOT_DIR}/needs-you-list-${scheme}.png`);
  }
});

/**
 * Visual review shots of the two removal questions.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();
const FRONTEND = "id:workspace-agent-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

test("screenshots of the removal questions light and dark", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-remove-agent.tsx", {
      platform: "macos",
      width: 1100,
      height: 720,
      colorScheme: scheme,
    });
    await app.waitFor(FRONTEND);
    await app.press(FRONTEND);
    await app.press("id:workspace-remove");
    await app.waitFor("id:remove-agent");
    await app.screenshot(`${SCREENSHOT_DIR}/remove-ask-${scheme}.png`);
    await app.press("id:remove-agent-confirm");
    await app.waitUntil(() => app.texts().map(String).includes("Remove anyway"));
    await app.screenshot(`${SCREENSHOT_DIR}/remove-unsaved-${scheme}.png`);
  }
});

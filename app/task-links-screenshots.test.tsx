/**
 * Visual review shots of a task's decisions and links.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

const LINKS = [
  ["Needs", "bbbbbbbb-0000-4000-8000-000000000002"],
  ["Together with", "cccccccc-0000-4000-8000-000000000003"],
  ["Follow-up of", "dddddddd-0000-4000-8000-000000000004"],
] as const;

test("screenshots of decisions and links light and dark", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-task-links.tsx", {
      platform: "macos",
      width: 560,
      height: 720,
      colorScheme: scheme,
    });
    await app.waitFor("id:task-decisions");
    for (const [kind, id] of LINKS) {
      await app.press("id:task-link-toggle");
      await app.press(`text:${kind}`);
      await app.type("id:task-link-search", id.slice(0, 8));
      await app.press(`id:task-link-pick-${id}`);
      await app.waitFor("id:task-link-form", { state: "gone" });
    }
    await app.screenshot(`${SCREENSHOT_DIR}/task-links-${scheme}.png`);
    await app.press("id:task-link-toggle");
    await app.type("id:task-link-search", "o");
    await app.screenshot(`${SCREENSHOT_DIR}/task-links-add-${scheme}.png`);
  }
});

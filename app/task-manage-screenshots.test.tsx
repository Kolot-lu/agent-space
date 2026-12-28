/**
 * Visual review shots of editing, cancelling and a cancelled task.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

const SHOTS = [
  { name: "edit", file: "test-task-manage", open: "id:task-edit", wait: "id:task-edit-form" },
  { name: "cancel", file: "test-task-manage", open: "id:task-cancel-open", wait: "id:task-cancel" },
  { name: "cancelled", file: "test-task-manage-cancelled", open: null, wait: "id:task-cancelled" },
];

test("screenshots of the task edit form, cancel dialog and cancelled task", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    for (const shot of SHOTS) {
      const app = await open(`./tests/${shot.file}.tsx`, {
        platform: "macos",
        width: 560,
        height: 640,
        colorScheme: scheme,
      });
      await app.waitFor("id:task-detail");
      if (shot.open != null) {
        await app.press(shot.open);
      }
      await app.waitFor(shot.wait);
      await app.screenshot(`${SCREENSHOT_DIR}/task-${shot.name}-${scheme}.png`);
    }
  }
});

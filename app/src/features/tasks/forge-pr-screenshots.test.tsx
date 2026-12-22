/**
 * Task card PR chip and Review PR section shots. Set `KAS_SCREENSHOT_DIR` to save PNGs.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();
const REVIEW_TASK = "id:task-card-dddddddd-dddd-4ddd-8ddd-ddddddddddd1";

test("screenshots of the task card chip and the Review PR section", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const board = await openShot(scheme);
    await board.waitFor(`${REVIEW_TASK}-pr`);
    await board.screenshot(`${SCREENSHOT_DIR}/task-card-pr-chip-${scheme}.png`);

    const review = await openShot(scheme);
    await review.press(REVIEW_TASK);
    await review.waitFor("id:review-pr-42");
    await review.press("id:forge-pr-block");
    await review.waitFor("id:review-pr-42-blocked");
    await review.screenshot(`${SCREENSHOT_DIR}/review-pr-section-${scheme}.png`);
  }
});

async function openShot(colorScheme: "light" | "dark") {
  return open("./forge-pr-harness.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme,
  });
}

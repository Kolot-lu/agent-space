/**
 * Visual review shots for the Timeline tab in the real shell.
 * Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";
import {
  REVIEW_TASK_CHECKPOINTS,
  REVIEW_TASK_TODO,
} from "./tests/tasks-review-sample";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

async function takeOrSkip(
  shot: () => Promise<unknown>,
): Promise<"taken" | "skipped"> {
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

async function openTimeline(
  file: string,
  taskId: string,
  scheme: "light" | "dark",
) {
  const app = await open(file, {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: scheme,
  });
  await app.waitFor("id:top-bar");
  await app.waitFor("id:workspace-nav-tasks");
  await app.press("id:workspace-nav-tasks");
  await app.waitFor("id:tasks-board");
  await app.press(`id:task-card-${taskId}`, { position: { x: 24, y: 12 } });
  await app.waitFor("id:task-detail");
  await app.press("text:Timeline");
  await app.waitFor("id:task-detail-timeline");
  return app;
}

test("screenshots of Timeline tab states", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  for (const scheme of ["light", "dark"] as const) {
    const lanes = await openTimeline(
      "./tests/test-tasks-timeline.tsx",
      REVIEW_TASK_CHECKPOINTS,
      scheme,
    );
    await lanes.waitFor("id:timeline-bar-1");
    await lanes.press("id:timeline-bar-1");
    await lanes.waitFor("id:timeline-open-agent");
    const lanesShot = await takeOrSkip(() =>
      lanes.screenshot(
        `${SCREENSHOT_DIR}/tasks-timeline-lanes-${scheme}.png`,
      ),
    );
    if (lanesShot === "skipped") {
      return;
    }

    const empty = await openTimeline(
      "./tests/test-tasks-timeline-empty.tsx",
      REVIEW_TASK_TODO,
      scheme,
    );
    await empty.waitFor("id:timeline-empty");
    const emptyShot = await takeOrSkip(() =>
      empty.screenshot(
        `${SCREENSHOT_DIR}/tasks-timeline-empty-${scheme}.png`,
      ),
    );
    if (emptyShot === "skipped") {
      return;
    }

    const error = await openTimeline(
      "./tests/test-tasks-timeline-error.tsx",
      REVIEW_TASK_CHECKPOINTS,
      scheme,
    );
    await error.waitFor("id:timeline-error");
    const errorShot = await takeOrSkip(() =>
      error.screenshot(
        `${SCREENSHOT_DIR}/tasks-timeline-error-${scheme}.png`,
      ),
    );
    if (errorShot === "skipped") {
      return;
    }
  }
});

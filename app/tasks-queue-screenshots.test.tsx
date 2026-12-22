/**
 * Visual review shots for the Tasks merge-queue tab.
 * Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";
import { QUEUE_ENTRY_BLOCKED, QUEUE_ENTRY_CHECKING } from "./tests/tasks-queue-sample";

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

async function openQueueShot(
  file: string,
  scheme: "light" | "dark",
  wait: string,
) {
  const app = await open(file, {
    platform: "macos",
    width: 1280,
    height: 800,
    colorScheme: scheme,
  });
  await app.waitFor("id:top-bar");
  await app.waitFor("id:workspace-nav-tasks");
  await app.press("id:workspace-nav-tasks");
  await app.waitFor("id:tasks-view-queue");
  await app.press("id:tasks-view-queue");
  await app.waitFor(`id:${wait}`);
  return app;
}

test("screenshots of the Tasks merge-queue tab", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  const populatedLight = await openQueueShot(
    "./tests/test-tasks-queue-populated.tsx",
    "light",
    `tasks-queue-row-${QUEUE_ENTRY_CHECKING}`,
  );
  let result = await takeOrSkip(() =>
    populatedLight.screenshot(`${SCREENSHOT_DIR}/tasks-queue-populated-light.png`),
  );
  if (result === "skipped") {
    return;
  }
  const populatedDark = await openQueueShot(
    "./tests/test-tasks-queue-populated.tsx",
    "dark",
    `tasks-queue-row-${QUEUE_ENTRY_CHECKING}`,
  );
  result = await takeOrSkip(() =>
    populatedDark.screenshot(`${SCREENSHOT_DIR}/tasks-queue-populated-dark.png`),
  );
  if (result === "skipped") {
    return;
  }
  const detail = await openQueueShot(
    "./tests/test-tasks-queue-populated.tsx",
    "light",
    `tasks-queue-row-${QUEUE_ENTRY_CHECKING}`,
  );
  await detail.press(`id:tasks-queue-open-${QUEUE_ENTRY_CHECKING}`);
  await detail.waitFor("id:task-detail");
  result = await takeOrSkip(() =>
    detail.screenshot(`${SCREENSHOT_DIR}/tasks-queue-detail-light.png`),
  );
  if (result === "skipped") {
    return;
  }
  const empty = await openQueueShot(
    "./tests/test-tasks-queue-empty.tsx",
    "light",
    "tasks-queue-empty",
  );
  result = await takeOrSkip(() =>
    empty.screenshot(`${SCREENSHOT_DIR}/tasks-queue-empty-light.png`),
  );
  if (result === "skipped") {
    return;
  }
  const failed = await openQueueShot(
    "./tests/test-tasks-queue-failed.tsx",
    "light",
    `tasks-queue-row-${QUEUE_ENTRY_BLOCKED}`,
  );
  await takeOrSkip(() =>
    failed.screenshot(`${SCREENSHOT_DIR}/tasks-queue-failed-light.png`),
  );
});

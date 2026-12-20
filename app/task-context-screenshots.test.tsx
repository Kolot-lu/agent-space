/**
 * Visual review shots for the Context at start tab.
 * Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";
import {
  CONTEXT_TASK_EMPTY,
  CONTEXT_TASK_SNAPSHOT,
} from "./tests/task-context-sample";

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

async function openContext(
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
  await app.press("text:Context at start");
  await app.waitFor("id:task-detail-context");
  return app;
}

test("screenshots of Context at start tab states", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  const light = await openContext(
    "./tests/test-task-context.tsx",
    CONTEXT_TASK_SNAPSHOT,
    "light",
  );
  await light.waitFor("id:task-context-intro");
  if (
    (await takeOrSkip(() =>
      light.screenshot(`${SCREENSHOT_DIR}/task-context-snapshot-light.png`),
    )) === "skipped"
  ) {
    return;
  }

  const dark = await openContext(
    "./tests/test-task-context.tsx",
    CONTEXT_TASK_SNAPSHOT,
    "dark",
  );
  await dark.waitFor("id:task-context-intro");
  await takeOrSkip(() =>
    dark.screenshot(`${SCREENSHOT_DIR}/task-context-snapshot-dark.png`),
  );

  const empty = await openContext(
    "./tests/test-task-context-empty.tsx",
    CONTEXT_TASK_EMPTY,
    "light",
  );
  await empty.waitFor("id:task-context-empty");
  await takeOrSkip(() =>
    empty.screenshot(`${SCREENSHOT_DIR}/task-context-empty-light.png`),
  );

  const live = await openContext(
    "./tests/test-task-context-empty.tsx",
    CONTEXT_TASK_EMPTY,
    "light",
  );
  await live.waitFor("id:task-context-show-now");
  await live.press("id:task-context-show-now");
  await live.waitFor("id:task-context-intro");
  await takeOrSkip(() =>
    live.screenshot(`${SCREENSHOT_DIR}/task-context-live-light.png`),
  );
});

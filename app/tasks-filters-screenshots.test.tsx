/**
 * Visual review shots for the Tasks filters.
 * Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";
import { FILTER_PHASE_ONE } from "./tests/tasks-filters-sample";
import { QUEUE_ENTRY_CHECKING } from "./tests/tasks-queue-sample";
import { REVIEW_TASK_CLEAN } from "./tests/tasks-review-sample";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

type Shot = { name: string; width: number; height: number; scheme: "light" | "dark" };

const SHOTS: Shot[] = [
  { name: "1440-light", width: 1440, height: 900, scheme: "light" },
  { name: "1440-dark", width: 1440, height: 900, scheme: "dark" },
  { name: "1100-light", width: 1100, height: 700, scheme: "light" },
];

async function openTasks(shot: Shot) {
  const app = await open("./tests/test-tasks-filters.tsx", {
    platform: "macos",
    width: shot.width,
    height: shot.height,
    colorScheme: shot.scheme,
  });
  await app.waitFor("id:workspace-nav-tasks");
  await app.press("id:workspace-nav-tasks");
  await app.waitFor(`id:task-card-${REVIEW_TASK_CLEAN}`);
  await app.waitFor("id:tasks-filters");
  return app;
}

async function choose(app: Awaited<ReturnType<typeof openTasks>>, select: string, value: string) {
  await app.press(`id:tasks-filter-${select}`);
  await app.waitFor(`id:tasks-filter-${select}-option-${value}`);
  await app.press(`id:tasks-filter-${select}-option-${value}`);
}

test("screenshots of the Tasks filters", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const shot of SHOTS) {
    const board = await openTasks(shot);
    await board.screenshot(`${SCREENSHOT_DIR}/board-unfiltered-${shot.name}.png`);
    await choose(board, "role", "backend");
    await choose(board, "phase", FILTER_PHASE_ONE);
    await board.waitUntil(() => !board.shows("id:task-card-11111111-1111-4111-8111-111111111203"));
    await board.screenshot(`${SCREENSHOT_DIR}/board-filtered-${shot.name}.png`);
    await board.press("id:tasks-view-queue");
    await board.waitFor(`id:tasks-queue-row-${QUEUE_ENTRY_CHECKING}`);
    await board.screenshot(`${SCREENSHOT_DIR}/queue-filtered-${shot.name}.png`);
  }
});

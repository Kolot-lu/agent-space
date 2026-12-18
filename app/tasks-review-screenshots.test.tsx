/**
 * Visual review shots for the task detail Review panel in the real shell.
 * Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";
import {
  REVIEW_TASK_CLEAN,
  REVIEW_TASK_CONFLICTS,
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

type Shot = {
  readonly file: string;
  readonly taskId: string;
  readonly wait: string;
  readonly name: string;
  readonly afterOpen?: (app: Awaited<ReturnType<typeof open>>) => Promise<void>;
};

const SHOTS: readonly Shot[] = [
  {
    file: "./tests/test-tasks-review-spec.tsx",
    taskId: REVIEW_TASK_TODO,
    wait: "task-detail-spec",
    name: "spec",
  },
  {
    file: "./tests/test-tasks-review-clean.tsx",
    taskId: REVIEW_TASK_CLEAN,
    wait: "review-files-panel",
    name: "clean",
  },
  {
    file: "./tests/test-tasks-review-conflicts.tsx",
    taskId: REVIEW_TASK_CONFLICTS,
    wait: "review-conflicts-some",
    name: "conflicts",
  },
  {
    file: "./tests/test-tasks-review-merged.tsx",
    taskId: REVIEW_TASK_CLEAN,
    wait: "review-outcome-done",
    name: "merged",
    afterOpen: async (app) => {
      await app.waitFor("id:review-approve");
      await app.press("id:review-approve");
      await app.waitFor("id:review-outcome-done");
      await app.waitFor("id:review-nothing-to-merge");
      await app.waitUntil(
        () => app.accessibility("id:task-detail-status")?.label === "Done",
      );
    },
  },
];

const SIZES = [
  { width: 1440, height: 900, tag: "1440" },
  { width: 1100, height: 700, tag: "1100" },
] as const;

test("screenshots of task detail Spec and Review states", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  for (const scheme of ["light", "dark"] as const) {
    for (const size of SIZES) {
      for (const shot of SHOTS) {
        const app = await open(shot.file, {
          platform: "macos",
          width: size.width,
          height: size.height,
          colorScheme: scheme,
        });
        await app.waitFor("id:top-bar");
        await app.waitFor("id:workspace-nav-tasks");
        await app.press("id:workspace-nav-tasks");
        await app.waitFor("id:tasks-board");
        // Press near the title so the assignee chip below is not hit.
        await app.press(`id:task-card-${shot.taskId}`, {
          position: { x: 24, y: 12 },
        });
        if (shot.afterOpen != null) {
          await shot.afterOpen(app);
        }
        await app.waitFor(`id:${shot.wait}`);
        const result = await takeOrSkip(() =>
          app.screenshot(
            `${SCREENSHOT_DIR}/tasks-review-${shot.name}-${size.tag}-${scheme}.png`,
          ),
        );
        if (result === "skipped") {
          return;
        }
      }
    }
  }
});

/**
 * Visual review shots for the Checkpoints tab in the real shell.
 * Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";
import { REVIEW_TASK_CHECKPOINTS } from "./tests/tasks-review-sample";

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
  readonly name: string;
  readonly wait: string;
  readonly afterOpen?: (app: Awaited<ReturnType<typeof open>>) => Promise<void>;
};

const SHOTS: readonly Shot[] = [
  {
    name: "list",
    wait: "checkpoints-timeline",
  },
  {
    name: "diff",
    wait: "checkpoint-files-3",
    afterOpen: async (app) => {
      await app.waitFor("id:checkpoint-diff-3");
      await app.press("id:checkpoint-diff-3");
      await app.waitFor("id:checkpoint-files-3");
    },
  },
  {
    name: "confirm",
    wait: "checkpoint-confirm-3",
    afterOpen: async (app) => {
      await app.waitFor("id:checkpoint-rollback-3");
      await app.press("id:checkpoint-rollback-3");
      await app.waitFor("id:checkpoint-confirm-3");
    },
  },
  {
    name: "result",
    wait: "checkpoints-rollback-result",
    afterOpen: async (app) => {
      await app.waitFor("id:checkpoint-rollback-3");
      await app.press("id:checkpoint-rollback-3");
      await app.waitFor("id:checkpoint-confirm-go-3");
      await app.press("id:checkpoint-confirm-go-3");
      await app.waitFor("id:checkpoints-rollback-result");
    },
  },
];

const SIZES = [
  { width: 1440, height: 900, tag: "1440" },
  { width: 1100, height: 700, tag: "1100" },
] as const;

test("screenshots of Checkpoints tab states", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  for (const scheme of ["light", "dark"] as const) {
    for (const size of SIZES) {
      // Brief asks 1440 light+dark and 1100 light only.
      if (size.tag === "1100" && scheme === "dark") {
        continue;
      }
      for (const shot of SHOTS) {
        const app = await open("./tests/test-tasks-checkpoints.tsx", {
          platform: "macos",
          width: size.width,
          height: size.height,
          colorScheme: scheme,
        });
        await app.waitFor("id:top-bar");
        await app.waitFor("id:workspace-nav-tasks");
        await app.press("id:workspace-nav-tasks");
        await app.waitFor("id:tasks-board");
        await app.press(`id:task-card-${REVIEW_TASK_CHECKPOINTS}`, {
          position: { x: 24, y: 12 },
        });
        await app.waitFor("id:task-detail");
        await app.press("text:Checkpoints");
        await app.waitFor("id:task-detail-checkpoints");
        if (shot.afterOpen != null) {
          await shot.afterOpen(app);
        }
        await app.waitFor(`id:${shot.wait}`);
        const result = await takeOrSkip(() =>
          app.screenshot(
            `${SCREENSHOT_DIR}/tasks-checkpoints-${shot.name}-${size.tag}-${scheme}.png`,
          ),
        );
        if (result === "skipped") {
          return;
        }
      }
    }
  }
});

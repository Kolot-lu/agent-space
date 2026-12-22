/**
 * Visual review shots for merge-queue Review-tab states.
 * Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";
import { REVIEW_TASK_CLEAN } from "./tests/tasks-review-sample";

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

const SHOTS = [
  { mode: "merge-queue-mode-queued", wait: "review-merge-queue-queued", name: "queued" },
  {
    mode: "merge-queue-mode-checking",
    wait: "review-merge-queue-checking",
    name: "checking",
  },
  {
    mode: "merge-queue-mode-sent",
    wait: "review-merge-queue-sent_back",
    name: "sent-back",
  },
  {
    mode: "merge-queue-mode-blocked",
    wait: "review-merge-queue-blocked",
    name: "blocked",
  },
] as const;

test("screenshots of merge-queue Review-tab states", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    for (const shot of SHOTS) {
      if (shot.name !== "blocked" && scheme === "dark") {
        continue;
      }
      const app = await open("./src/features/tasks/review-merge-queue-harness.tsx", {
        platform: "macos",
        width: 900,
        height: 700,
        colorScheme: scheme,
      });
      if (shot.mode !== "merge-queue-mode-queued") {
        await app.press(`id:${shot.mode}`);
      }
      await app.waitFor(`id:${shot.wait}`);
      const result = await takeOrSkip(() =>
        app.screenshot(`${SCREENSHOT_DIR}/merge-queue-${shot.name}-${scheme}.png`),
      );
      if (result === "skipped") {
        return;
      }
    }
  }
});

test("screenshots of merge-queue banners on the real Review tab", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  const shots = [
    {
      file: "./tests/test-tasks-review-merge-checking.tsx",
      wait: "review-merge-queue-checking",
      name: "review-checking",
    },
    {
      file: "./tests/test-tasks-review-merge-blocked.tsx",
      wait: "review-merge-queue-blocked",
      name: "review-blocked-two-repo",
    },
    {
      file: "./tests/test-tasks-review-merge-queued.tsx",
      wait: "review-merge-queue-queued",
      name: "review-queued",
    },
  ] as const;
  for (const shot of shots) {
    const app = await open(shot.file, {
      platform: "macos",
      width: 1280,
      height: 800,
      colorScheme: "light",
    });
    await app.waitFor("id:top-bar");
    await app.waitFor("id:workspace-nav-tasks");
    await app.press("id:workspace-nav-tasks");
    await app.waitFor("id:tasks-board");
    await app.press(`id:task-card-${REVIEW_TASK_CLEAN}`, {
      position: { x: 24, y: 12 },
    });
    await app.waitFor("id:task-detail-review");
    await app.waitFor(`id:${shot.wait}`);
    const result = await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/merge-queue-${shot.name}-light.png`),
    );
    if (result === "skipped") {
      return;
    }
  }
});

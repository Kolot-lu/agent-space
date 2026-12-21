/**
 * Reviewer UI shots. Set `KAS_SCREENSHOT_DIR` and run with `--target macos`.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("screenshots of the reviewer card and the task review block", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  await shot(
    "./reviewer-settings-shot-suggested.tsx",
    "id:reviewer-choice",
    "autonomy-reviewer-suggested-light.png",
    "light",
  );
  await shot(
    "./reviewer-settings-shot-picked.tsx",
    "id:reviewer-model",
    "autonomy-reviewer-picked-dark.png",
    "dark",
  );
  await shot(
    "./reviewer-review-shot-done.tsx",
    "id:reviewer-verdict",
    "task-review-done-light.png",
    "light",
  );
  await shot(
    "./reviewer-review-shot-done.tsx",
    "id:reviewer-verdict",
    "task-review-done-dark.png",
    "dark",
  );
  await shot(
    "./reviewer-review-shot-running.tsx",
    "id:reviewer-decide-note",
    "task-review-running-light.png",
    "light",
  );
});

async function shot(
  file: string,
  wait: string,
  name: string,
  colorScheme: "light" | "dark",
): Promise<void> {
  const app = await open(file, {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme,
  });
  await app.waitFor(wait);
  await takeShot(app, `${SCREENSHOT_DIR}/${name}`);
}

async function takeShot(
  app: Awaited<ReturnType<typeof open>>,
  path: string,
): Promise<void> {
  try {
    await app.screenshot(path);
  } catch (error) {
    if (!(error instanceof Error) || !error.message.includes("real platform")) {
      throw error;
    }
  }
}

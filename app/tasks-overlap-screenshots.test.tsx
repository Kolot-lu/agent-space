/**
 * Visual review shots for overlap chips on the tasks board.
 * Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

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

async function openBoard(
  file: string,
  scheme: "light" | "dark",
): Promise<Awaited<ReturnType<typeof open>>> {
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
  return app;
}

test("screenshots of overlap chips on the tasks board", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  const pairLight = await openBoard(
    "./tests/test-tasks-overlap-pair.tsx",
    "light",
  );
  await pairLight.waitFor("id:task-card-11111111-1111-4111-8111-111111111201-overlap");
  const pairLightShot = await takeOrSkip(() =>
    pairLight.screenshot(`${SCREENSHOT_DIR}/tasks-overlap-pair-light.png`),
  );
  if (pairLightShot === "skipped") {
    return;
  }

  const pairDark = await openBoard(
    "./tests/test-tasks-overlap-pair.tsx",
    "dark",
  );
  await pairDark.waitFor("id:task-card-11111111-1111-4111-8111-111111111201-overlap");
  const pairDarkShot = await takeOrSkip(() =>
    pairDark.screenshot(`${SCREENSHOT_DIR}/tasks-overlap-pair-dark.png`),
  );
  if (pairDarkShot === "skipped") {
    return;
  }

  const two = await openBoard("./tests/test-tasks-overlap-two.tsx", "light");
  await two.waitFor("id:task-card-11111111-1111-4111-8111-111111111201-overlap");
  await takeOrSkip(() =>
    two.screenshot(`${SCREENSHOT_DIR}/tasks-overlap-two-light.png`),
  );
});

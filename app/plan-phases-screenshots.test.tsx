/**
 * Visual review shots for the Plan Phases tab.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";
import { busyTaskId } from "./tests/plan-sample";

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

async function openPlan(file: string, scheme: "light" | "dark") {
  return open(file, {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: scheme,
  });
}

async function openPhases(
  file: string,
  scheme: "light" | "dark",
): Promise<Awaited<ReturnType<typeof openPlan>>> {
  const app = await openPlan(file, scheme);
  await app.waitFor("id:plan-phases");
  return app;
}

for (const scheme of ["light", "dark"] as const) {
  test(`screenshots of a project under way, ${scheme}`, async () => {
    if (SCREENSHOT_DIR === "") {
      return;
    }
    const app = await openPhases("./tests/test-plan-busy.tsx", scheme);
    await app.waitFor(`id:plan-phase-task-${busyTaskId(2, 26)}`);
    if (
      (await takeOrSkip(() =>
        app.screenshot(`${SCREENSHOT_DIR}/plan-phases-${scheme}.png`),
      )) === "skipped"
    ) {
      return;
    }
    await app.press(`id:plan-phase-task-${busyTaskId(2, 26)}`);
    await app.waitFor("id:task-detail");
    await takeOrSkip(() => app.screenshot(`${SCREENSHOT_DIR}/plan-phases-task-${scheme}.png`));
  });
}

test("screenshots of the empty Phases states", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  const empty = await openPhases("./tests/test-plan-no-phases.tsx", "light");
  await empty.waitFor("id:plan-phases-empty");
  await takeOrSkip(() =>
    empty.screenshot(`${SCREENSHOT_DIR}/plan-phases-empty-light.png`),
  );
});

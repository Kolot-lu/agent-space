/**
 * Visual review shots for the Plan Phases tab.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";
import { PHASE_IDS } from "./tests/plan-sample";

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
  await app.waitFor("id:plan-tabs-phases");
  await app.press("id:plan-tabs-phases");
  await app.waitFor("id:plan-phases");
  return app;
}

test("screenshots of the Plan Phases tab", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  const light = await openPhases("./tests/test-plan-map.tsx", "light");
  await light.press(`id:plan-phase-toggle-${PHASE_IDS.orders}`);
  await light.waitFor(`id:plan-phase-tasks-${PHASE_IDS.orders}`);
  if (
    (await takeOrSkip(() =>
      light.screenshot(`${SCREENSHOT_DIR}/plan-phases-expanded-light.png`),
    )) === "skipped"
  ) {
    return;
  }

  const dark = await openPhases("./tests/test-plan-map.tsx", "dark");
  await dark.press(`id:plan-phase-toggle-${PHASE_IDS.orders}`);
  await dark.waitFor(`id:plan-phase-tasks-${PHASE_IDS.orders}`);
  await takeOrSkip(() =>
    dark.screenshot(`${SCREENSHOT_DIR}/plan-phases-expanded-dark.png`),
  );

  const empty = await openPhases("./tests/test-plan-no-phases.tsx", "light");
  await empty.waitFor("id:plan-phases-empty");
  await takeOrSkip(() =>
    empty.screenshot(`${SCREENSHOT_DIR}/plan-phases-empty-light.png`),
  );

  const none = await openPhases("./tests/test-plan-no-forecast.tsx", "light");
  await none.waitFor("No forecast yet");
  await takeOrSkip(() =>
    none.screenshot(`${SCREENSHOT_DIR}/plan-phases-no-forecast-light.png`),
  );
});

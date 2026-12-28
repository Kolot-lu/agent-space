/**
 * Visual review shots for the Plan mind map.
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
  const app = await open(file, {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: scheme,
  });
  await app.waitFor("id:plan-tabs-map");
  await app.press("id:plan-tabs-map");
  return app;
}

async function selectOrdersApi(
  app: Awaited<ReturnType<typeof openPlan>>,
): Promise<void> {
  await app.waitFor("id:plan-canvas");
  await app.keyboard.press("right");
  await app.keyboard.press("down");
  await app.keyboard.press("right");
  await app.keyboard.press("enter");
  await app.waitFor("id:plan-node-panel");
}

test("screenshots of the Plan mind map", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  const light = await openPlan("./tests/test-plan-map.tsx", "light");
  await selectOrdersApi(light);
  if (
    (await takeOrSkip(() =>
      light.screenshot(`${SCREENSHOT_DIR}/plan-map-selected-light.png`),
    )) === "skipped"
  ) {
    return;
  }

  const dark = await openPlan("./tests/test-plan-map.tsx", "dark");
  await selectOrdersApi(dark);
  await takeOrSkip(() =>
    dark.screenshot(`${SCREENSHOT_DIR}/plan-map-selected-dark.png`),
  );

  const live = await openPlan("./tests/test-plan-live.tsx", "light");
  await live.waitFor("id:plan-live-banner");
  await live.press("id:plan-fit");
  await takeOrSkip(() => live.screenshot(`${SCREENSHOT_DIR}/plan-live-light.png`));

  const phase = await openPlan("./tests/test-plan-map.tsx", "light");
  await phase.waitFor("id:plan-phase");
  await phase.press("id:plan-phase");
  await phase.press(`id:plan-phase-option-${PHASE_IDS.orders}`);
  await takeOrSkip(() =>
    phase.screenshot(`${SCREENSHOT_DIR}/plan-phase-filter-light.png`),
  );

  const collapsed = await openPlan("./tests/test-plan-map.tsx", "light");
  await collapsed.waitFor("Listing & filters");
  await takeOrSkip(() =>
    collapsed.screenshot(`${SCREENSHOT_DIR}/plan-branch-expanded-light.png`),
  );
  await collapsed.keyboard.press("right");
  await collapsed.keyboard.press("space");
  await collapsed.waitUntil(
    () => !collapsed.texts().includes("Listing & filters"),
  );
  await collapsed.press("id:plan-fit");
  await takeOrSkip(() =>
    collapsed.screenshot(`${SCREENSHOT_DIR}/plan-branch-collapsed-light.png`),
  );

  const zoomed = await openPlan("./tests/test-plan-map.tsx", "light");
  await zoomed.waitFor("id:plan-zoom-in");
  await zoomed.press("id:plan-zoom-in");
  await zoomed.press("id:plan-zoom-in");
  await zoomed.press("id:plan-zoom-in");
  await zoomed.waitFor("152%");
  await takeOrSkip(() =>
    zoomed.screenshot(`${SCREENSHOT_DIR}/plan-zoom-150-light.png`),
  );

  const empty = await openPlan("./tests/test-plan-empty.tsx", "light");
  await empty.waitFor("id:plan-empty");
  await takeOrSkip(() => empty.screenshot(`${SCREENSHOT_DIR}/plan-empty-light.png`));
});

for (const scheme of ["light", "dark"] as const) {
  test(`screenshots of arrows within one column, ${scheme}`, async () => {
    if (SCREENSHOT_DIR === "") {
      return;
    }
    const app = await openPlan("./tests/test-plan-column.tsx", scheme);
    await app.waitFor("id:plan-canvas");
    await app.press("id:plan-fit");
    if (
      (await takeOrSkip(() =>
        app.screenshot(`${SCREENSHOT_DIR}/plan-arrows-${scheme}.png`),
      )) === "skipped"
    ) {
      return;
    }
    // From the root: into the column, then down to a module with arrows both ways.
    for (const key of ["right", "down", "down", "down", "enter"]) {
      await app.keyboard.press(key);
    }
    await app.waitFor("id:plan-node-panel");
    await app.press("id:plan-fit");
    await takeOrSkip(() => app.screenshot(`${SCREENSHOT_DIR}/plan-arrows-selected-${scheme}.png`));
  });
}

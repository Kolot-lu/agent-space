import process from "process";
import { expect, open, test } from "nsh/test";
import { appTexts } from "../questions/question-test-texts";
import { commandLog } from "../tooling/tooling-test-log";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();
const SIZE = { platform: "macos", width: 760, height: 360 } as const;

async function openHarness(mode: string) {
  const app = await open(`./model-chips-harness-${mode}.tsx`, SIZE);
  await app.waitFor("id:composer-model");
  return app;
}

const hasText = (app: { texts: () => unknown[] }, part: string) =>
  appTexts(app).some((text) => text.includes(part));

test("the meter shows real occupancy from the agent", async () => {
  const app = await openHarness("normal");
  await app.waitFor("id:composer-context");
  expect(hasText(app, "144K / 400K")).toBe(true);
});

test("the meter is hidden when the context is unknown", async () => {
  const app = await openHarness("unknown");
  await app.waitUntil(() => hasText(app, "Opus 5.5"));
  expect(app.shows("id:composer-context")).toBe(false);
});

test("choosing a model switches the live agent and updates the label", async () => {
  const app = await openHarness("normal");
  await app.waitUntil(() => hasText(app, "Opus 5.5"));
  await app.press("id:composer-model");
  await app.waitFor("id:composer-model-option-sonnet");
  await app.press("id:composer-model-option-sonnet");
  await app.waitUntil(() => commandLog(app).includes('"type":"set_agent_model"'));
  expect(commandLog(app)).toContain('"model":"sonnet"');
  await app.waitUntil(() => hasText(app, "Sonnet 5.5"));
});

test("choosing an effort keeps the model", async () => {
  const app = await openHarness("normal");
  await app.press("id:composer-effort");
  await app.waitFor("id:composer-effort-option-low");
  await app.press("id:composer-effort-option-low");
  await app.waitUntil(() => commandLog(app).includes('"reasoning_effort":"low"'));
  expect(commandLog(app)).toContain('"model":"opus"');
});

test("a rejected switch reverts the label and shows the error", async () => {
  const app = await openHarness("reject");
  await app.press("id:composer-model");
  await app.waitFor("id:composer-model-option-sonnet");
  await app.press("id:composer-model-option-sonnet");
  await app.waitFor("id:composer-model-error");
  expect(hasText(app, "cannot switch models live")).toBe(true);
  expect(hasText(app, "Opus 5.5")).toBe(true);
  expect(hasText(app, "Sonnet 5.5")).toBe(false);
});

test("a long model list opens inside a scroll viewport", async () => {
  const app = await openHarness("long");
  await app.press("id:composer-model");
  await app.waitFor("id:composer-model-option-model-1");
  expect(app.shows("id:composer-model-scroll")).toBe(true);
  expect(app.shows("id:composer-model-option-model-13")).toBe(true);
});

test("screenshots of the context meter and the model menu", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    for (const mode of ["normal", "warn", "danger"] as const) {
      const app = await open(`./model-chips-harness-${mode}.tsx`, { ...SIZE, colorScheme: scheme });
      await app.waitFor("id:composer-context");
      await app.screenshot(`${SCREENSHOT_DIR}/context-meter-${mode}-${scheme}.png`);
    }
    const menu = await open("./model-chips-harness-normal.tsx", { ...SIZE, colorScheme: scheme });
    await menu.waitFor("id:composer-model");
    await menu.press("id:composer-model");
    await menu.waitFor("id:composer-model-option-sonnet");
    await menu.screenshot(`${SCREENSHOT_DIR}/model-menu-${scheme}.png`);
    const long = await open("./model-chips-harness-long.tsx", { ...SIZE, colorScheme: scheme });
    await long.waitFor("id:composer-model");
    await long.press("id:composer-model");
    await long.waitFor("id:composer-model-option-model-1");
    await long.screenshot(`${SCREENSHOT_DIR}/model-menu-long-${scheme}.png`);
  }
});

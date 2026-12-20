import { expect, test } from "nsh/test";
import { open } from "nsh/test";
import { PHASE_IDS, TASK_IDS } from "./tests/plan-sample";

async function openPhases(file: string) {
  const app = await open(file, { width: 1440, height: 900 });
  await app.waitFor("id:plan-tabs-phases");
  await app.press("id:plan-tabs-phases");
  await app.waitFor("id:plan-phases");
  return app;
}

test("phase rows show goal, exit, percent and every forecast case", async () => {
  const app = await openPhases("./tests/test-plan-map.tsx");
  await app.waitFor("id:plan-product-summary");
  expect(app.count("id:plan-phase")).toBe(0);
  expect(app.texts()).toContain("62%");
  expect(app.texts()).toContain(
    "~20 h left (P50) · 28 h cautious (P85) · medium confidence",
  );
  expect(app.texts()).toContain("1 · Foundations");
  expect(app.texts()).toContain("Goal: schema, catalog, CI");
  expect(app.texts()).toContain("Exit: catalog endpoints live; CI green on main");
  expect(app.texts()).toContain("100%");
  expect(app.texts()).toContain(
    "~2 h left (P50) · 3 h cautious (P85) · high confidence",
  );
  expect(app.texts()).toContain("Goal: customers can place orders");
  expect(app.texts()).toContain("55%");
  expect(app.texts()).toContain(
    "~12 h left (P50) · 18 h cautious (P85) · low confidence",
  );
  expect(app.texts()).toContain(
    "~6 h left (P50) · 9 h cautious (P85) · medium confidence",
  );
});

test("a phase with no forecast says so", async () => {
  const app = await openPhases("./tests/test-plan-no-forecast.tsx");
  await app.waitFor("3 · Admin");
  expect(app.texts()).toContain("No forecast yet");
});

test("expanding a phase fetches its tasks", async () => {
  const app = await openPhases("./tests/test-plan-map.tsx");
  await app.waitFor(`id:plan-phase-toggle-${PHASE_IDS.orders}`);
  expect(app.count(`id:plan-phase-task-${TASK_IDS.ordersApi}`)).toBe(0);
  await app.press(`id:plan-phase-toggle-${PHASE_IDS.orders}`);
  await app.waitFor(`id:plan-phase-task-${TASK_IDS.ordersApi}`);
  expect(app.texts()).toContain("Orders API");
  expect(app.texts()).toContain("Checkout UI");
  expect(app.texts()).toContain("In progress");
  expect(app.texts()).toContain("Review");
});

test("plan_changed refreshes an expanded phase and keeps it open", async () => {
  const app = await openPhases("./tests/test-plan-phases-refresh.tsx");
  await app.press(`id:plan-phase-toggle-${PHASE_IDS.orders}`);
  await app.waitFor("Orders API refreshed");
  expect(app.count(`id:plan-phase-tasks-${PHASE_IDS.orders}`)).toBe(1);
  expect(app.texts()).toContain("Checkout UI");
});

test("empty phases explain that the coordinator adds them", async () => {
  const app = await openPhases("./tests/test-plan-no-phases.tsx");
  await app.waitFor("id:plan-phases-empty");
  await app.waitFor("The coordinator adds phases when it plans the project.");
  expect(app.count("id:plan-phase")).toBe(0);
});

test("a phase without tasks shows the empty task state", async () => {
  const app = await openPhases("./tests/test-plan-map.tsx");
  await app.press(`id:plan-phase-toggle-${PHASE_IDS.handover}`);
  await app.waitFor(`id:plan-phase-empty-tasks-${PHASE_IDS.handover}`);
  await app.waitFor("No tasks in this phase yet.");
});

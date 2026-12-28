import { expect, test } from "nsh/test";
import { open } from "nsh/test";
import { PHASE_IDS, TASK_IDS, busyTaskId } from "./tests/plan-sample";

async function openPhases(file: string) {
  const app = await open(file, { width: 1440, height: 900 });
  await app.waitFor("id:plan-phases");
  return app;
}

type App = Awaited<ReturnType<typeof openPhases>>;

const row = (phase: number, index: number): string => `id:plan-phase-task-${busyTaskId(phase, index)}`;

const top = (app: App, selector: string): number => app.layout(selector)!.y;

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

test("the plan opens on Phases with the current phase expanded", async () => {
  const app = await openPhases("./tests/test-plan-map.tsx");
  await app.waitFor(`id:plan-phase-task-${TASK_IDS.ordersApi}`);
  expect(app.count("id:plan-canvas")).toBe(0);
  expect(app.count(`id:plan-phase-task-${TASK_IDS.admin}`)).toBe(0);
  expect(app.texts()).toContain("Now: 2 · Orders & payments");
  expect(app.texts()).toContain("In progress");
  expect(app.texts()).toContain("Review");

  await app.press(`id:plan-phase-toggle-${PHASE_IDS.admin}`);
  await app.waitFor(`id:plan-phase-task-${TASK_IDS.admin}`);
});

test("the summary says where the project is and what comes next", async () => {
  const app = await openPhases("./tests/test-plan-busy.tsx");
  await app.waitFor("id:plan-now-phase");
  expect(app.texts()).toContain("Now: 2 · Orders & payments");
  expect(app.texts()).toContain("81%");
  expect(app.texts()).toContain("5 tasks left · 2 in progress · 1 in review · backend, frontend");
  expect(app.texts()).toContain("Next: Refund endpoint");
  expect(app.texts()).toContain("2 items wait for you");
  await app.press("id:plan-now-waiting");
  await app.waitFor("Feed opened");
});

test("open tasks come first, done ones fold into one row and cancelled ones are left out", async () => {
  const app = await openPhases("./tests/test-plan-busy.tsx");
  await app.waitFor(row(2, 26));
  expect(top(app, row(2, 26)) < top(app, row(2, 27))).toBe(true);
  expect(top(app, row(2, 28)) < top(app, row(2, 0))).toBe(true);
  expect(top(app, row(2, 0)) < top(app, row(2, 29))).toBe(true);
  expect(top(app, row(2, 29)) < top(app, `id:plan-phase-done-${PHASE_IDS.orders}`)).toBe(true);
  expect(app.texts()).toContain("Done: 25");
  expect(app.count(row(2, 1))).toBe(0);
  expect(app.count(row(2, 30))).toBe(0);

  await app.press(`id:plan-phase-done-${PHASE_IDS.orders}`);
  await app.waitFor(row(2, 1));
  expect(app.count(row(2, 30))).toBe(0);
});

test("a task row opens the task, and Escape closes it", async () => {
  const app = await openPhases("./tests/test-plan-busy.tsx");
  await app.waitFor(row(2, 26));
  await app.press(row(2, 26));
  await app.waitFor("id:task-detail");
  await app.keyboard.press("escape");
  await app.waitFor("id:task-detail", { state: "gone" });
});

test("what the user opened and folded stays through a live update", async () => {
  const app = await openPhases("./tests/test-plan-phases-live.tsx");
  await app.waitFor(row(2, 26));
  await app.press(`id:plan-phase-toggle-${PHASE_IDS.foundations}`);
  await app.waitFor(row(1, 14));
  await app.press(`id:plan-phase-toggle-${PHASE_IDS.orders}`);
  await app.waitFor(row(2, 26), { state: "gone" });

  await app.press("id:plan-finish-task");
  await app.waitFor("4 tasks left · 1 in progress · 1 in review · frontend, backend");
  expect(app.count(row(1, 14))).toBe(1);
  expect(app.count(row(2, 26))).toBe(0);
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

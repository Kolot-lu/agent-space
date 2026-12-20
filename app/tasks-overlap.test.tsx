import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";
import {
  OVERLAP_CHECKOUT,
  OVERLAP_DONE,
  OVERLAP_ORDERS,
  OVERLAP_PAY,
  OVERLAP_TODO,
} from "./tests/tasks-overlap-sample";

async function openBoard(file: string) {
  const app = await openHarness(file, { width: 1280, height: 800 });
  await app.waitFor("id:top-bar");
  await app.waitFor("id:workspace-nav-tasks");
  await app.press("id:workspace-nav-tasks");
  await app.waitFor("id:tasks-board");
  return app;
}

test("pair chips show on both In progress and Review cards", async () => {
  const app = await openBoard("./tests/test-tasks-overlap-pair.tsx");
  await app.waitFor(`id:task-card-${OVERLAP_ORDERS}-overlap`);
  await app.waitFor(`id:task-card-${OVERLAP_CHECKOUT}-overlap`);
  expect(app.shows(`id:task-card-${OVERLAP_TODO}-overlap`)).toBe(false);
  expect(app.shows(`id:task-card-${OVERLAP_DONE}-overlap`)).toBe(false);
  const texts = screenTexts(app);
  expect(
    texts.some((text) =>
      text.includes("touches crates/orders/** (+1) also edited by “Checkout UI”"),
    ),
  ).toBe(true);
  expect(
    texts.some((text) =>
      text.includes("touches crates/orders/** (+1) also edited by “Orders API”"),
    ),
  ).toBe(true);
});

test("a card overlapping two tasks names one title and the rest", async () => {
  const app = await openBoard("./tests/test-tasks-overlap-two.tsx");
  await app.waitFor(`id:task-card-${OVERLAP_ORDERS}-overlap`);
  await app.waitFor(`id:task-card-${OVERLAP_PAY}-overlap`);
  const texts = screenTexts(app);
  expect(
    texts.some((text) =>
      text.includes(
        "touches crates/orders/** (+1) also edited by “Checkout UI” and 1 more",
      ),
    ),
  ).toBe(true);
});

test("overlaps_changed refetch hides chips when the pair is gone", async () => {
  const app = await openBoard("./tests/test-tasks-overlap-pair.tsx");
  await app.waitFor(`id:task-card-${OVERLAP_ORDERS}-overlap`);
  await app.press("id:tasks-overlap-sim-clear");
  await app.waitUntil(
    () => !app.shows(`id:task-card-${OVERLAP_ORDERS}-overlap`),
  );
  expect(app.shows(`id:task-card-${OVERLAP_CHECKOUT}-overlap`)).toBe(false);
});

test("moving a partner to Done refetches and drops the chips", async () => {
  const app = await openBoard("./tests/test-tasks-overlap-pair.tsx");
  await app.waitFor(`id:task-card-${OVERLAP_ORDERS}-overlap`);
  await app.press("id:tasks-overlap-sim-done");
  await app.waitUntil(
    () => !app.shows(`id:task-card-${OVERLAP_ORDERS}-overlap`),
  );
  expect(app.shows(`id:task-card-${OVERLAP_CHECKOUT}-overlap`)).toBe(false);
});

test("selecting a card with an overlap chip still opens detail", async () => {
  const app = await openBoard("./tests/test-tasks-overlap-pair.tsx");
  await app.waitFor(`id:task-card-${OVERLAP_ORDERS}-overlap`);
  await app.press(`id:task-card-${OVERLAP_ORDERS}`, {
    position: { x: 24, y: 12 },
  });
  await app.waitFor("id:task-detail");
  expect(screenTexts(app)).toContain("Orders API");
});

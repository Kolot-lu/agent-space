import { expect, open, test } from "nsh/test";
import {
  FILTER_NODE_EMPTY,
  FILTER_NODE_ORDERS,
  FILTER_NODE_PAYMENTS,
  FILTER_PHASE_ONE,
  FILTER_PHASE_TWO,
} from "./tests/tasks-filters-sample";
import {
  QUEUE_ENTRY_BLOCKED,
  QUEUE_ENTRY_CHECKING,
  QUEUE_ENTRY_MERGED,
  QUEUE_ENTRY_QUEUED,
  QUEUE_ENTRY_SENT,
} from "./tests/tasks-queue-sample";
import {
  REVIEW_TASK_CLEAN,
  REVIEW_TASK_CONFLICTS,
  REVIEW_TASK_INPLACE,
  REVIEW_TASK_TODO,
} from "./tests/tasks-review-sample";

const CARD = (id: string) => `id:task-card-${id}`;

async function openBoard(file = "./tests/test-tasks-filters.tsx") {
  const app = await open(file, { platform: "macos", width: 1440, height: 900 });
  await app.waitFor("id:workspace-nav-tasks");
  await app.press("id:workspace-nav-tasks");
  await app.waitFor(CARD(REVIEW_TASK_CLEAN));
  await app.waitFor("id:tasks-filters");
  return app;
}

async function choose(app: Awaited<ReturnType<typeof openBoard>>, select: string, value: string) {
  await app.press(`id:tasks-filter-${select}`);
  await app.waitFor(`id:tasks-filter-${select}-option-${value}`);
  await app.press(`id:tasks-filter-${select}-option-${value}`);
}

test("filter bar shows the three selects with All selected", async () => {
  const app = await openBoard();
  const text = app.texts();
  expect(text).toContain("Phase");
  expect(text).toContain("Role");
  expect(text).toContain("Plan node");
  expect(text).toContain("All phases");
  expect(text).toContain("All roles");
  expect(text).toContain("All nodes");
});

test("option lists come from the project's phases, roles and plan nodes", async () => {
  const app = await openBoard();
  await app.press("id:tasks-filter-phase");
  await app.waitFor(`id:tasks-filter-phase-option-${FILTER_PHASE_ONE}`);
  expect(app.shows(`id:tasks-filter-phase-option-${FILTER_PHASE_TWO}`)).toBe(true);
  expect(app.texts()).toContain("1 · Foundations");
  expect(app.texts()).toContain("2 · Orders & payments");
  await app.press(`id:tasks-filter-phase-option-${FILTER_PHASE_ONE}`);
  await app.press("id:tasks-filter-role");
  await app.waitFor("id:tasks-filter-role-option-tests");
  expect(app.shows("id:tasks-filter-role-option-backend")).toBe(true);
  expect(app.shows("id:tasks-filter-role-option-frontend")).toBe(true);
  await app.press("id:tasks-filter-role-option-tests");
  await app.press("id:tasks-filter-node");
  await app.waitFor(`id:tasks-filter-node-option-${FILTER_NODE_ORDERS}`);
  expect(app.shows(`id:tasks-filter-node-option-${FILTER_NODE_PAYMENTS}`)).toBe(true);
  expect(app.shows(`id:tasks-filter-node-option-${FILTER_NODE_EMPTY}`)).toBe(false);
});

test("role and phase filters narrow the board", async () => {
  const app = await openBoard();
  await choose(app, "role", "backend");
  await app.waitUntil(() => !app.shows(CARD(REVIEW_TASK_TODO)));
  expect(app.shows(CARD(REVIEW_TASK_CLEAN))).toBe(true);
  expect(app.shows(CARD(REVIEW_TASK_CONFLICTS))).toBe(false);
  await choose(app, "phase", FILTER_PHASE_TWO);
  await app.waitUntil(() => !app.shows(CARD(REVIEW_TASK_CLEAN)));
  expect(app.shows(CARD(REVIEW_TASK_INPLACE))).toBe(true);
});

test("plan node filter keeps only tasks linked to the node", async () => {
  const app = await openBoard();
  await choose(app, "node", FILTER_NODE_PAYMENTS);
  await app.waitUntil(() => !app.shows(CARD(REVIEW_TASK_CLEAN)));
  expect(app.shows(CARD(REVIEW_TASK_CONFLICTS))).toBe(true);
  expect(app.shows(CARD(REVIEW_TASK_INPLACE))).toBe(true);
  expect(app.shows(CARD(REVIEW_TASK_TODO))).toBe(false);
});

test("filters apply to the merge queue and survive switching tabs", async () => {
  const app = await openBoard();
  await choose(app, "phase", FILTER_PHASE_ONE);
  await app.waitUntil(() => !app.shows(CARD(REVIEW_TASK_TODO)));
  await app.press("id:tasks-view-queue");
  await app.waitFor(`id:tasks-queue-row-${QUEUE_ENTRY_CHECKING}`);
  expect(app.shows(`id:tasks-queue-row-${QUEUE_ENTRY_SENT}`)).toBe(true);
  expect(app.shows(`id:tasks-queue-row-${QUEUE_ENTRY_MERGED}`)).toBe(true);
  expect(app.shows(`id:tasks-queue-row-${QUEUE_ENTRY_QUEUED}`)).toBe(false);
  expect(app.shows(`id:tasks-queue-row-${QUEUE_ENTRY_BLOCKED}`)).toBe(false);
  expect(app.shows("id:tasks-filters")).toBe(true);
  await choose(app, "role", "tests");
  await app.waitUntil(() => !app.shows(`id:tasks-queue-row-${QUEUE_ENTRY_CHECKING}`));
  expect(app.shows(`id:tasks-queue-row-${QUEUE_ENTRY_SENT}`)).toBe(true);
  await app.press("id:tasks-view-board");
  await app.waitFor(CARD(REVIEW_TASK_CONFLICTS));
  expect(app.shows(CARD(REVIEW_TASK_CLEAN))).toBe(false);
});

test("a queue with no match says so", async () => {
  const app = await openBoard();
  await choose(app, "role", "frontend");
  await choose(app, "phase", FILTER_PHASE_ONE);
  await app.press("id:tasks-view-queue");
  await app.waitFor("id:tasks-queue-empty");
  expect(app.texts()).toContain("Nothing matches the filters");
});

test("filters reset to All when the project changes", async () => {
  const app = await open("./tests/test-tasks-filters-switch.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
  });
  await app.waitFor(CARD(REVIEW_TASK_CLEAN));
  await app.waitFor("id:tasks-filters");
  await choose(app, "role", "tests");
  await app.waitUntil(() => !app.shows(CARD(REVIEW_TASK_CLEAN)));
  await app.press("id:tasks-filters-switch");
  await app.waitUntil(() => app.shows(CARD(REVIEW_TASK_CLEAN)));
  expect(app.texts()).toContain("All roles");
});

import { expect, test } from "nsh/test";
import { open } from "nsh/test";
import { openHarness, screenTexts } from "./harness";
import {
  REVIEW_TASK_CHECKPOINTS,
  REVIEW_TASK_TODO,
} from "./tests/tasks-review-sample";

async function openTasksBoard(file: string) {
  const app = await openHarness(file, { width: 1280, height: 800 });
  await app.waitFor("id:top-bar");
  await app.waitFor("id:workspace-nav-tasks");
  await app.press("id:workspace-nav-tasks");
  await app.waitFor("id:tasks-board");
  return app;
}

async function openTimelineTab(
  app: Awaited<ReturnType<typeof openTasksBoard>>,
  taskId: string,
): Promise<void> {
  await app.press(`id:task-card-${taskId}`, { position: { x: 24, y: 12 } });
  await app.waitFor("id:task-detail");
  await app.press("text:Timeline");
  await app.waitFor("id:task-detail-timeline");
}

test("timeline loads lanes from a fake timeline", async () => {
  const app = await openTasksBoard("./tests/test-tasks-timeline.tsx");
  await openTimelineTab(app, REVIEW_TASK_CHECKPOINTS);
  await app.waitFor("id:timeline-lanes");
  expect(app.shows("id:timeline-lane-turn")).toBe(true);
  expect(app.shows("id:timeline-lane-tool_call")).toBe(true);
  expect(app.shows("id:timeline-lane-command")).toBe(true);
  expect(app.shows("id:timeline-lane-message")).toBe(true);
  expect(app.shows("id:timeline-lane-checkpoint")).toBe(true);
  expect(app.shows("id:timeline-lane-review")).toBe(true);
  expect(screenTexts(app)).toContain("Turns");
  expect(screenTexts(app)).toContain("Tool calls");
  expect(screenTexts(app)).toContain("Commands");
  expect(screenTexts(app)).toContain("Messages");
  expect(screenTexts(app)).toContain("Checkpoints");
  expect(screenTexts(app)).toContain("Review");
});

test("empty timeline shows the empty state", async () => {
  const app = await openTasksBoard("./tests/test-tasks-timeline-empty.tsx");
  await openTimelineTab(app, REVIEW_TASK_TODO);
  await app.waitFor("id:timeline-empty");
  expect(screenTexts(app)).toContain(
    "No activity yet — the timeline fills once the task starts",
  );
});

test("timeline error shows Retry and reloads", async () => {
  const app = await openTasksBoard("./tests/test-tasks-timeline-error.tsx");
  await openTimelineTab(app, REVIEW_TASK_CHECKPOINTS);
  await app.waitFor("id:timeline-error");
  expect(screenTexts(app)).toContain("timeline unavailable");
  await app.press("id:timeline-retry");
  await app.waitFor("id:timeline-lanes");
});

test("clicking a bar selects it and shows the panel", async () => {
  const app = await openTasksBoard("./tests/test-tasks-timeline.tsx");
  await openTimelineTab(app, REVIEW_TASK_CHECKPOINTS);
  await app.waitFor("id:timeline-bar-0");
  await app.press("id:timeline-bar-0");
  await app.waitFor("id:timeline-selection");
  expect(screenTexts(app).some((text) => text.includes("Before work started"))).toBe(
    true,
  );
});

test("checkpoint Show diff calls the existing diff action", async () => {
  const app = await openTasksBoard("./tests/test-tasks-timeline.tsx");
  await openTimelineTab(app, REVIEW_TASK_CHECKPOINTS);
  await app.waitFor("id:timeline-bar-0");
  await app.press("id:timeline-bar-0");
  await app.waitFor("id:timeline-show-diff");
  await app.press("id:timeline-show-diff");
  await app.waitFor("id:timeline-checkpoint-files");
  expect(screenTexts(app)).toContain("crates/orders/src/validate.rs");
  expect(screenTexts(app)).toContain("checkpoint_diff");
});

test("truncated timeline shows the cap note", async () => {
  const app = await openTasksBoard("./tests/test-tasks-timeline-truncated.tsx");
  await openTimelineTab(app, REVIEW_TASK_CHECKPOINTS);
  await app.waitFor("id:timeline-truncated");
  expect(screenTexts(app)).toContain("Showing the first 5000 events");
});

test("Left and Right move the selected entry", async () => {
  const app = await openTasksBoard("./tests/test-tasks-timeline.tsx");
  await openTimelineTab(app, REVIEW_TASK_CHECKPOINTS);
  await app.waitFor("id:timeline-bar-0");
  await app.press("id:timeline-bar-0");
  await app.waitFor("id:timeline-selection-title");
  expect(screenTexts(app)).toContain("Checkpoints · Before work started");
  await app.keyboard.press("right");
  await app.waitUntil(() =>
    screenTexts(app).includes("Turns · Plan the orders API"),
  );
  await app.keyboard.press("left");
  await app.waitUntil(() =>
    screenTexts(app).includes("Checkpoints · Before work started"),
  );
});

test("play advances and stops when the tab hides", async () => {
  const app = await open("./tests/test-tasks-timeline.tsx", {
    platform: "macos",
    width: 1280,
    height: 800,
    clock: { time: Date.now() },
  });
  await app.waitFor("id:top-bar");
  await app.waitFor("id:workspace-nav-tasks");
  await app.press("id:workspace-nav-tasks");
  await app.waitFor("id:tasks-board");
  await app.press(`id:task-card-${REVIEW_TASK_CHECKPOINTS}`, {
    position: { x: 24, y: 12 },
  });
  await app.waitFor("id:task-detail");
  await app.press("text:Timeline");
  await app.waitFor("id:timeline-scrub-time");
  const clock = app.clock;
  expect(clock).not.toBe(null);
  clock!.pause();
  const before = screenTexts(app).find((text) => /^\d{2}:\d{2}$/.test(text));
  await app.press("id:timeline-play");
  await clock!.runFor(90_000);
  await app.waitUntil(() => {
    const now = screenTexts(app).find((text) => /^\d{2}:\d{2}$/.test(text));
    return now != null && now !== before;
  });
  await app.press("text:Spec");
  await app.waitUntil(() => !app.shows("id:task-detail-timeline"));
  await clock!.runFor(5_000);
  await app.press("text:Timeline");
  await app.waitFor("id:timeline-play");
  expect(app.shows("label:Play replay")).toBe(true);
});

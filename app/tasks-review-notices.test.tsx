import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";
import { REVIEW_TASK_CLEAN } from "./tests/tasks-review-sample";
import { APPROVE_REFUSAL, LONG_TITLES } from "./tests/tasks-review-harness";

async function openReview(file: string) {
  const app = await openHarness(file, { width: 1280, height: 800 });
  await app.waitFor("id:workspace-nav-tasks");
  await app.press("id:workspace-nav-tasks");
  await app.waitFor("id:tasks-board");
  await app.press(`id:task-card-${REVIEW_TASK_CLEAN}`, { position: { x: 24, y: 12 } });
  await app.waitFor("id:review-files-panel");
  return app;
}

test("no notice when the review lists no other work", async () => {
  const app = await openReview("./tests/test-tasks-review-clean.tsx");
  expect(app.shows("id:review-may-include")).toBe(false);
});

test("one other task is named above the files", async () => {
  const app = await openReview("./tests/test-tasks-review-may-include-one.tsx");
  await app.waitFor("id:review-may-include");
  expect(screenTexts(app)).toContain(
    "This diff may also contain work from: “Add the export button”",
  );
});

test("several long titles are all shown in full", async () => {
  const app = await openReview("./tests/test-tasks-review-may-include-long.tsx");
  await app.waitFor("id:review-may-include");
  const text = screenTexts(app).find((item) => item.startsWith("This diff may also contain"));
  for (const title of LONG_TITLES) {
    expect(text ?? "").toContain(title);
  }
});

test("a refused approve shows the whole message", async () => {
  const app = await openReview("./tests/test-tasks-review-refused.tsx");
  await app.press("id:review-approve");
  await app.waitFor("id:review-action-error");
  expect(screenTexts(app).some((item) => item.includes(APPROVE_REFUSAL))).toBe(true);
});

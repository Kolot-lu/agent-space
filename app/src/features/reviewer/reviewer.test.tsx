import { expect, open, test } from "nsh/test";
import { appTexts } from "../questions/question-test-texts";

function joined(app: { texts: () => unknown[] }): string {
  return appTexts(app).join("\n");
}

async function openReviewer(file: string) {
  return open(file, { platform: "macos", width: 1100, height: 900 });
}

async function saveAndLog(
  app: Awaited<ReturnType<typeof openReviewer>>,
): Promise<string> {
  await app.press("id:reviewer-save");
  await app.waitUntil(() => joined(app).includes('"type":"set_reviewer_policy"'));
  return joined(app);
}

test("card toggle and suggested save omit the model choice", async () => {
  const app = await openReviewer("./reviewer-card-harness.tsx");
  await app.waitFor("id:reviewer-choice");
  await app.press("id:reviewer-enabled");
  const log = await saveAndLog(app);
  expect(log.includes('"enabled":false')).toBe(true);
  expect(log.includes('"choice"')).toBe(false);
});

test("card picked save sends the model choice", async () => {
  const app = await openReviewer("./reviewer-card-harness.tsx");
  await app.waitFor("id:reviewer-choice");
  await app.press("id:reviewer-choice");
  await app.waitFor("id:reviewer-choice-option-picked");
  await app.press("id:reviewer-choice-option-picked");
  await app.waitFor("id:reviewer-model");
  const log = await saveAndLog(app);
  expect(log.includes('"choice"')).toBe(true);
  expect(log.includes('"provider":"claude"')).toBe(true);
});

test("card load shows the saved model", async () => {
  const app = await openReviewer("./reviewer-card-saved-harness.tsx");
  await app.waitFor("id:reviewer-model");
  expect(joined(app)).toContain("opus");
});

test("card save error stays inline", async () => {
  const app = await openReviewer("./reviewer-card-error-harness.tsx");
  await app.waitFor("id:reviewer-save");
  await app.press("id:reviewer-save");
  await app.waitFor("id:reviewer-save-error");
  expect(joined(app)).toContain("reviewer save failed");
});

test("queued, running and cancelled reviews show their state line", async () => {
  const queued = await openReviewer("./reviewer-block-queued.tsx");
  await queued.waitFor("id:reviewer-state");
  expect(joined(queued)).toContain("Reviewer");
  expect(joined(queued)).toContain("Reviewer queued");
  expect(joined(queued)).toContain("Deciding now cancels the review.");

  const running = await openReviewer("./reviewer-block-running.tsx");
  await running.waitFor("id:reviewer-state");
  expect(joined(running)).toContain("Reviewer is checking this task");
  expect(joined(running)).toContain("Deciding now cancels the review.");

  const cancelled = await openReviewer("./reviewer-block-cancelled.tsx");
  await cancelled.waitFor("id:reviewer-state");
  expect(joined(cancelled)).toContain("Review cancelled");
  expect(cancelled.shows("id:reviewer-decide-note")).toBe(false);
});

test("done review shows verdict, findings and collapsed earlier reviews", async () => {
  const app = await openReviewer("./reviewer-block-done.tsx");
  await app.waitFor("id:reviewer-verdict");
  const texts = joined(app);
  expect(texts).toContain("Reviewer");
  expect(texts).toContain("Changes requested");
  expect(texts).toContain("Blocker");
  expect(texts).toContain("Minor");
  expect(texts).toContain("Nit");
  expect(texts).toContain("src/session.rs:42");
  expect(texts).toContain("src/session.rs:88");
  expect(app.shows("id:reviewer-earlier")).toBe(true);
  expect(app.shows("id:reviewer-earlier-bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbb005")).toBe(
    false,
  );
  await app.press("id:reviewer-earlier");
  await app.waitFor("id:reviewer-earlier-bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbb005");
  expect(app.shows("id:reviewer-decide-note")).toBe(false);
});

test("block is hidden when the reviewer is off and there are no records", async () => {
  const app = await openReviewer("./reviewer-block-hidden.tsx");
  await app.waitUntil(() => joined(app).includes('"type":"list_task_reviews"'));
  expect(app.shows("id:reviewer-block")).toBe(false);
});

test("reload on task_review_changed only for this task", async () => {
  const app = await openReviewer("./reviewer-block-reload.tsx");
  await app.waitFor("id:reviewer-state");
  expect(joined(app)).toContain("Reviewer queued");
  await app.press("id:reviewer-harness-emit-other");
  expect(countLists(joined(app))).toBe(1);
  expect(joined(app)).toContain("Reviewer queued");
  expect(app.shows("id:reviewer-verdict")).toBe(false);
  await app.press("id:reviewer-harness-emit-this");
  await app.waitFor("id:reviewer-verdict");
  expect(joined(app)).toContain("Changes requested");
  expect(countLists(joined(app))).toBe(2);
});

function countLists(log: string): number {
  return log.split('"type":"list_task_reviews"').length - 1;
}

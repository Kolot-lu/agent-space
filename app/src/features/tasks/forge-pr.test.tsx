import { expect, open, test } from "nsh/test";

async function openTasks() {
  return open("./forge-pr-harness.tsx", { platform: "macos", width: 1440, height: 900 });
}

test("the board card shows the pull request chip with CI state", async () => {
  const app = await openTasks();
  await app.waitFor("id:task-card-dddddddd-dddd-4ddd-8ddd-ddddddddddd1-pr");
  expect(app.texts().join("\n")).toContain("PR #42 · CI passing");
  expect(app.shows("id:task-card-dddddddd-dddd-4ddd-8ddd-ddddddddddd3-pr")).toBe(false);
});

test("the chip follows forge_changed", async () => {
  const app = await openTasks();
  await app.waitFor("id:task-card-dddddddd-dddd-4ddd-8ddd-ddddddddddd1-pr");
  await app.press("id:forge-pr-fail");
  await app.waitUntil(() => app.texts().join("\n").includes("PR #42 · CI failed"));
});

test("the Review tab shows the pull request, threads, blocked reason and Sync now", async () => {
  const app = await openTasks();
  await app.press("id:task-card-dddddddd-dddd-4ddd-8ddd-ddddddddddd1");
  await app.waitFor("id:review-pr-42");
  const text = app.texts().join("\n");
  expect(text).toContain("PR #42 · CI passing");
  expect(text).toContain("1 open review thread");
  expect(app.shows("id:review-pr-42-blocked")).toBe(false);
  await app.press("id:forge-pr-block");
  await app.waitFor("id:review-pr-42-blocked");
  expect(app.texts().join("\n")).toContain("Blocked: review required");
  await app.press("id:review-pr-sync");
  await app.waitUntil(() => app.texts().join("\n").includes('"type":"sync_forge_now"'));
});

test("the Merge queue tab says merge checks run on the host for mapped repositories", async () => {
  const app = await openTasks();
  await app.waitFor("id:tasks-view");
  await app.press("text:Merge queue");
  await app.waitUntil(() =>
    app.texts().join("\n").includes("PR mode: merge checks run on GitHub"),
  );
  expect(app.shows("id:tasks-queue-no-checks-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa1")).toBe(false);
});

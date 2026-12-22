import { expect, open, test } from "nsh/test";

async function openQueue() {
  return open("./review-merge-queue-harness.tsx", {
    platform: "macos",
    width: 900,
    height: 700,
  });
}

test("queued banner shows position and cancel", async () => {
  const app = await openQueue();
  await app.waitFor("id:review-merge-queue-queued");
  expect(app.texts().join("\n")).toContain("Queued for merge (#2)");
  expect(app.shows("id:review-merge-cancel")).toBe(true);
  expect(app.shows("id:review-merge-retry")).toBe(false);
});

test("checking banner shows running checks", async () => {
  const app = await openQueue();
  await app.waitFor("id:merge-queue-mode-checking");
  await app.press("id:merge-queue-mode-checking");
  await app.waitUntil(() =>
    app.texts().join("\n").includes("Running checks 2/3"),
  );
});

test("sent-back banner shows the failed check", async () => {
  const app = await openQueue();
  await app.press("id:merge-queue-mode-sent");
  await app.waitFor("id:review-merge-queue-sent_back");
  expect(app.texts().join("\n")).toContain("Sent back: check fmt failed");
  expect(app.texts().join("\n")).not.toContain("run c1");
  expect(app.shows("id:review-merge-retry")).toBe(false);
});

test("blocked banner retries and cancels", async () => {
  const app = await openQueue();
  await app.press("id:merge-queue-mode-blocked");
  await app.waitFor("id:review-merge-retry");
  expect(app.texts().join("\n")).toContain("Blocked: target kept moving");
  await app.press("id:review-merge-retry");
  await app.waitUntil(() =>
    app.texts().join("\n").includes('"type":"retry_merge"'),
  );
  await app.press("id:review-merge-cancel");
  await app.waitUntil(() =>
    app.texts().join("\n").includes('"type":"cancel_merge"'),
  );
});

/**
 * Messages with a target: Approve/Reject on one pending item, Open otherwise; Rules badge.
 */
import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

const ROW = "message-row-22222222-2222-4222-8222-0000000000";
const SIZE = { width: 1200, height: 900 };

async function openMessages() {
  const app = await openHarness("./tests/test-message-actions.tsx", SIZE);
  await app.waitFor("id:workspace-nav-messages");
  await app.press("id:workspace-nav-messages");
  await app.waitFor("id:messages-list");
  return app;
}

function log(app: { texts: () => readonly unknown[] }): string {
  return screenTexts(app as never).join("\n");
}

test("a changeset with one pending item gets Approve and Reject", async () => {
  const app = await openMessages();
  await app.waitFor(`id:${ROW}01-actions-approve`);
  expect(app.shows(`id:${ROW}01-actions-reject`)).toBe(true);
  expect(screenTexts(app)).toContain("1 change needs approval");
  await app.press(`id:${ROW}01-actions-approve`);
  await app.waitUntil(() => screenTexts(app).includes("Nothing waits for approval"));
  expect(log(app)).toContain("approve_change");
  expect(app.shows(`id:${ROW}01-actions-approve`)).toBe(false);
});

test("a changeset with several pending items opens the review", async () => {
  const app = await openMessages();
  await app.waitFor(`id:${ROW}02-actions-open`);
  expect(screenTexts(app)).toContain("2 changes need approval");
  await app.press(`id:${ROW}02-actions-open`);
  await app.waitUntil(() => log(app).includes("review:aaaaaaaa-aaaa-4aaa-8aaa-0000000000c2"));
});

test("a proposed rule gets Approve; afterwards it reads active", async () => {
  const app = await openMessages();
  await app.waitFor(`id:${ROW}03-actions-approve`);
  await app.press(`id:${ROW}03-actions-approve`);
  await app.waitUntil(() => screenTexts(app).includes("Rule is active"));
  expect(log(app)).toContain("approve_rule");
});

test("rule proposals open Rules on the Proposed tab", async () => {
  const app = await openMessages();
  await app.waitFor(`id:${ROW}04-actions-open`);
  await app.press(`id:${ROW}04-actions-open`);
  await app.waitFor("id:rules-proposed");
});

test("a page target opens that settings section; a plain message has no actions", async () => {
  const app = await openMessages();
  await app.waitFor(`id:${ROW}05-actions-open`);
  expect(app.shows(`id:${ROW}06-actions`)).toBe(false);
  await app.press(`id:${ROW}05-actions-open`);
  await app.waitFor("id:project-settings-shell");
});

test("the Rules badge shows proposed rules and follows rules_changed", async () => {
  const app = await openHarness("./tests/test-message-actions.tsx", SIZE);
  await app.waitFor("id:workspace-nav-rules-count");
  expect(screenTexts(app)).toContain("3");
  await app.press("id:ma-rules-changed");
  await app.waitUntil(() => screenTexts(app).includes("2"));
});

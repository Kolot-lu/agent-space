import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

const FRONTEND = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

function hasText(texts: readonly string[], needle: string): boolean {
  return texts.some((text) => text.includes(needle));
}

test("asleep agent: pill, session rows in the transcript and Wake now", async () => {
  const app = await openHarness("./tests/test-sessions-asleep.tsx");
  await app.waitFor("id:workspace-session-action");
  await app.waitFor("id:activity-session-9");
  const texts = screenTexts(app);
  expect(hasText(texts, "Asleep · wakes on your next message")).toBe(true);
  expect(hasText(texts, "Session closed to free memory (idle 15 min)")).toBe(true);
  expect(hasText(texts, "Started a fresh session; context restored from task notes")).toBe(true);
  expect(hasText(texts, "Session closed to free memory (task approved)")).toBe(true);
  expect(hasText(texts, "Wake now")).toBe(true);

  await app.press("id:workspace-session-action");
  await app.waitUntil(() => hasText(screenTexts(app), "Sleep now"));
  expect(hasText(screenTexts(app), "wake_agent")).toBe(true);
});

test("queued agent shows its slot position and starts now", async () => {
  const app = await openHarness("./tests/test-sessions-queued.tsx");
  await app.waitFor("id:workspace-session-action");
  expect(hasText(screenTexts(app), "Queued for a session slot (#1)")).toBe(true);
  expect(hasText(screenTexts(app), "Start now")).toBe(true);
  await app.press("id:workspace-session-action");
  await app.waitUntil(() => hasText(screenTexts(app), "Sleep now"));
  expect(hasText(screenTexts(app), "start_queued_now")).toBe(true);
});

test("kept-awake agent offers Sleep now and says why it stays awake", async () => {
  const app = await openHarness("./tests/test-sessions-kept-awake.tsx");
  await app.waitFor("id:workspace-detail-kept-awake");
  expect(hasText(screenTexts(app), "Kept awake: dev server running")).toBe(true);
  expect(hasText(screenTexts(app), "Sleep now")).toBe(true);
});

test("limit wait with a closed session carries an asleep tag and no Sleep now", async () => {
  const app = await openHarness("./tests/test-sessions-limit-asleep.tsx");
  await app.waitFor("id:workspace-detail-limit-asleep");
  expect(app.shows("id:workspace-session-action")).toBe(false);
});

test("sessions chip lists the queue with Start now and the asleep count", async () => {
  const app = await openHarness("./tests/test-sessions-kept-awake.tsx");
  await app.waitFor("id:sessions-chip");
  expect(hasText(screenTexts(app), "Sessions 4/4 · 1 queued")).toBe(true);
  await app.press("id:sessions-chip");
  await app.waitFor("id:sessions-chip-popover");
  expect(hasText(screenTexts(app), "4 of 4 live · 2 asleep")).toBe(true);
  await app.press(`id:sessions-chip-start-${FRONTEND}`);
  await app.waitUntil(() => hasText(screenTexts(app), "start_queued_now"));
});

import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("paged history keeps the newest turn after load and remount", async () => {
  const app = await openHarness("./tests/test-activity-history-pages.tsx");
  await app.waitUntil(() =>
    screenTexts(app).some((text) => text.includes("second-user-turn")),
  );
  let texts = screenTexts(app);
  expect(texts.some((text) => text.includes("second-user-turn"))).toBe(true);
  expect(texts.some((text) => text.includes("second-turn-reply"))).toBe(true);

  await app.press("id:history-push-live");
  await app.waitUntil(() =>
    screenTexts(app).some((text) => text.includes("live-follow-up")),
  );

  await app.press("id:history-remount");
  await app.waitUntil(() =>
    screenTexts(app).some((text) => text.includes("live-follow-up")),
  );
  texts = screenTexts(app);
  expect(texts.some((text) => text.includes("second-user-turn"))).toBe(true);
  expect(texts.some((text) => text.includes("second-turn-reply"))).toBe(true);
  expect(texts.some((text) => text.includes("live-follow-up"))).toBe(true);
});

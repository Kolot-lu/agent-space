import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("history and live merge keep order without duplicates", async () => {
  const app = await openHarness("./tests/test-workspace-activity.tsx");
  await app.waitFor("id:activity-push-early");
  await app.press("id:activity-push-early");
  await app.waitUntil(() =>
    screenTexts(app).some(
      (t) => t.includes("history-two") && t.includes("live-before-history"),
    ),
  );
  const texts = screenTexts(app);
  const joined = texts.find(
    (t) => t.includes("history-two") && t.includes("live-before-history"),
  );
  expect(joined).toBeTruthy();
  expect(joined!.indexOf("history-two")).toBeLessThan(
    joined!.indexOf("live-before-history"),
  );
  expect(
    texts.filter((t) => t.includes("history-two") && t.includes("live-before-history")),
  ).toHaveLength(1);

  await app.press("id:activity-push-after");
  await app.waitUntil(() => screenTexts(app).some((t) => t.includes("Read src")));
  const after = screenTexts(app);
  expect(after.some((t) => t.includes("Read src"))).toBe(true);
  expect(after.some((t) => t === "ok" || t.includes("ok"))).toBe(true);
  expect(after.some((t) => t.includes("file ok"))).toBe(true);

  await app.press("id:activity-push-dup");
  await app.waitUntil(() => true);
  expect(
    screenTexts(app).filter(
      (t) => t.includes("history-two") && t.includes("live-before-history"),
    ),
  ).toHaveLength(1);
});

test("unread badge shows count for recipient agent", async () => {
  const app = await openHarness("./tests/test-workspace-activity.tsx");
  await app.waitUntil(() => {
    const texts = screenTexts(app);
    const coordinatorAt = texts.indexOf("coordinator");
    return coordinatorAt >= 0 && texts[coordinatorAt + 1] === "2";
  });
  const texts = screenTexts(app);
  expect(texts[texts.indexOf("coordinator") + 1]).toBe("2");
});

test("every AgentEventKind renders identifiable content", async () => {
  const app = await openHarness("./tests/test-workspace-kinds.tsx", {
    width: 720,
    height: 640,
  });
  await app.waitFor("id:kinds-log");
  const texts = screenTexts(app);
  expect(texts).toContain("Started");
  expect(texts.some((t) => t.includes("Please fix the checkout total"))).toBe(true);
  expect(texts.some((t) => t.includes("Hello world"))).toBe(true);
  expect(texts.some((t) => t.includes("thinking"))).toBe(true);
  expect(texts.some((t) => t.includes("Read file"))).toBe(true);
  expect(texts.some((t) => t.includes("ok body") || t === "ok")).toBe(true);
  expect(texts.some((t) => t.includes("Ship UI"))).toBe(true);
  expect(texts.some((t) => t.includes("Waiting for your approval"))).toBe(true);
  expect(texts.some((t) => t.includes("perm-1"))).toBe(false);
  expect(texts.some((t) => t.includes("usage"))).toBe(false);
  expect(texts.some((t) => t.includes("Turn finished"))).toBe(false);
  expect(texts.some((t) => t.includes("Hello world long text wraps here and continues"))).toBe(
    true,
  );
  expect(texts).toContain("boom");
  expect(texts.some((t) => t.includes("Exited"))).toBe(true);
});

import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("history and live merge keep order without duplicates", async () => {
  const app = await openHarness("./tests/test-workspace-activity.tsx");
  await app.waitFor("id:activity-push-early");
  await app.press("id:activity-push-early");
  await app.waitUntil(() => {
    const texts = screenTexts(app);
    return texts.includes("history-two") && texts.includes("live-before-history");
  });
  const texts = screenTexts(app);
  const historyAt = texts.indexOf("history-two");
  const liveAt = texts.indexOf("live-before-history");
  expect(historyAt).toBeGreaterThan(-1);
  expect(liveAt).toBeGreaterThan(historyAt);
  expect(texts.filter((t) => t === "history-two")).toHaveLength(1);
  expect(texts.filter((t) => t === "live-before-history")).toHaveLength(1);

  await app.press("id:activity-push-after");
  await app.waitUntil(() => screenTexts(app).some((t) => t.includes("Read src")));
  const after = screenTexts(app);
  expect(after.some((t) => t.includes("Read src"))).toBe(true);
  expect(after.some((t) => t === "ok" || t.includes("ok"))).toBe(true);
  expect(after.some((t) => t.includes("file ok"))).toBe(true);

  await app.press("id:activity-push-dup");
  await app.waitUntil(() => true);
  expect(screenTexts(app).filter((t) => t === "history-two")).toHaveLength(1);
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
  expect(texts.some((t) => t.includes("Hello world"))).toBe(true);
  expect(texts.some((t) => t.includes("thinking"))).toBe(true);
  expect(texts.some((t) => t.includes("Read file"))).toBe(true);
  expect(texts.some((t) => t.includes("ok body") || t === "ok")).toBe(true);
  expect(texts.some((t) => t.includes("Ship UI"))).toBe(true);
  expect(texts).toContain("Permission");
  expect(texts.some((t) => t.includes("perm-1"))).toBe(true);
  expect(texts.some((t) => t.includes("usage"))).toBe(true);
  expect(texts.some((t) => t.includes("Turn finished"))).toBe(true);
  expect(texts).toContain("boom");
  expect(texts.some((t) => t.includes("Exited"))).toBe(true);
});

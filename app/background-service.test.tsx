import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("a daemon found running shows in the top bar and the Settings card", async () => {
  const app = await openHarness("./tests/test-background-background.tsx");
  await app.waitFor("id:background-status");
  expect(
    screenTexts(app).some((text) => /Running in background since \d\d:\d\d · 2 agents/.test(text)),
  ).toBe(true);
  expect(app.shows("id:background-service-card")).toBe(true);
  expect(screenTexts(app)).toContain("Running");
  expect(
    screenTexts(app).some((text) => text.includes("Started by this app · up 3 h 12 min")),
  ).toBe(true);
  expect(screenTexts(app).some((text) => text.includes("Remote devices link: running"))).toBe(
    true,
  );
});

test("quit with working agents and a command asks; cancel keeps the app open", async () => {
  const app = await openHarness("./tests/test-background-background.tsx");
  await app.waitFor("id:background-service-card");
  await app.quitRequest();
  await app.waitFor("id:quit-dialog");
  expect(screenTexts(app)).toContain("2 agents and 1 command are working");
  await app.press("id:quit-dialog-cancel");
  await app.waitUntil(() => !app.shows("id:quit-dialog"));
  expect(app.quit()).toBe(false);
});

test("keep running in background quits the app", async () => {
  const app = await openHarness("./tests/test-background-background.tsx");
  await app.waitFor("id:background-service-card");
  await app.quitRequest();
  await app.waitFor("id:quit-dialog");
  await app.press("id:quit-dialog-keep");
  await app.waitUntil(() => app.quit());
});

test("quit with nothing working stops the service without asking", async () => {
  const app = await openHarness("./tests/test-background-idle.tsx");
  await app.waitFor("id:background-service-card");
  expect(app.shows("id:background-status")).toBe(false);
  await app.quitRequest();
  await app.waitUntil(() => app.quit());
  expect(app.shows("id:quit-dialog")).toBe(false);
});

test("Stop KAS service confirms while work is pending, then offers Start", async () => {
  const app = await openHarness("./tests/test-background-background.tsx");
  await app.waitFor("id:background-service-stop");
  await app.press("id:background-service-stop");
  await app.waitFor("id:background-service-confirm");
  expect(screenTexts(app)).toContain(
    "2 agents and 1 command are working. Stop the service?",
  );
  await app.press("id:background-service-confirm-stop");
  await app.waitFor("id:background-service-start");
  expect(screenTexts(app)).toContain("Stopped");
  expect(app.shows("id:background-start")).toBe(true);
  await app.press("id:background-service-start");
  await app.waitFor("id:background-service-stop");
  expect(screenTexts(app)).toContain("Running");
});

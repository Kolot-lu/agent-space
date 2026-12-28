import { expect, test, type App } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

const FIELD = "id:feed-composer";

async function openPaused(): Promise<App> {
  const app = await openHarness("./tests/test-feed-paused.tsx");
  await app.waitFor("id:workspace-stopped");
  return app;
}

test("the Feed says the coordinator is paused and Continue resumes it", async () => {
  const app = await openPaused();
  expect(screenTexts(app)).toContain("coordinator is paused. Write a message to continue.");
  expect(screenTexts(app).join()).toContain("Message to continue");
  await app.press("id:workspace-continue");
  await app.waitFor("id:workspace-stopped", { state: "gone" });
  expect(screenTexts(app)).toContain("sent:resume_agent");
});

test("a stopped or failed coordinator offers Start again, and a message needs no question", async () => {
  const app = await openPaused();
  await app.press("id:feed-harness-fail");
  expect(screenTexts(app)).toContain("coordinator failed: the provider did not answer");
  await app.press("id:feed-harness-stop");
  expect(screenTexts(app)).toContain("coordinator is stopped.");
  await app.type(FIELD, "carry on");
  await app.press("id:feed-send");
  await app.waitUntil(() => screenTexts(app).includes("sent:message:carry on"));
});

test("offline, the Feed cannot continue the coordinator", async () => {
  const app = await openPaused();
  await app.press("id:feed-harness-offline");
  expect(app.accessibility("id:workspace-continue")?.disabled).toBe(true);
});

import { expect, test, type App } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

const BACKEND = "id:workspace-agent-cccccccc-cccc-4ccc-8ccc-cccccccccccc";
const FEED = "id:feed-composer";
const CHAT = "id:workspace-send-input";

async function openFeed(): Promise<App> {
  const app = await openHarness("./tests/test-send-held.tsx", { width: 1200, height: 800 });
  await app.waitFor(FEED);
  return app;
}

const sent = (app: App): string =>
  screenTexts(app).find((text) => text.startsWith("sent:"))!.slice("sent:".length);

test("the Feed's message leaves the field at once and Enter cannot send it again", async () => {
  const app = await openFeed();
  await app.type(FEED, "ship it");
  await app.keyboard.press("enter");
  await app.keyboard.press("enter");
  expect(app.value(FEED)).toBe("");
  expect(sent(app)).toBe("feed=ship it");
  expect(screenTexts(app)).toContain("Sending…");
  expect(app.accessibility("id:feed-send")?.disabled).toBe(true);
  await app.type(FEED, "and then rest");
  await app.keyboard.press("enter");
  expect(app.value(FEED)).toBe("and then rest");
  expect(sent(app)).toBe("feed=ship it");
  await app.press("id:send-held-ok");
  await app.waitUntil(() => !screenTexts(app).includes("Sending…"));
  expect(app.value(FEED)).toBe("and then rest");
});

test("a failed send brings the text back, before what was typed meanwhile", async () => {
  const app = await openFeed();
  await app.type(FEED, "first");
  await app.keyboard.press("enter");
  await app.press("id:send-held-fail");
  await app.waitUntil(() => app.value(FEED) === "first");
  expect(screenTexts(app)).toContain("the agent did not start");
  // The focus is on the button just pressed: send with the button of the field.
  await app.press("id:feed-send");
  await app.type(FEED, "second");
  await app.press("id:send-held-fail");
  await app.waitUntil(() => (app.value(FEED) ?? "").includes("first"));
  await app.press("id:feed-send");
  expect(sent(app)).toBe("feed=first,feed=first,feed=first//second");
});

test("a slow send holds only its own conversation, and fails back into it", async () => {
  const app = await openFeed();
  await app.press(BACKEND);
  await app.type(CHAT, "wake up");
  await app.keyboard.press("enter");
  expect(app.value(CHAT)).toBe("");
  expect(screenTexts(app)).toContain("Waking up backend to send…");
  await app.press("id:workspace-nav-feed");
  await app.type(FEED, "status?");
  await app.keyboard.press("enter");
  expect(sent(app)).toBe("backend=wake up,feed=status?");
  await app.press("id:send-held-fail");
  await app.press(BACKEND);
  await app.waitUntil(() => app.value(CHAT) === "wake up");
});

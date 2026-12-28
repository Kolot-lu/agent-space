import { expect, open, test } from "nsh/test";

type App = Awaited<ReturnType<typeof open>>;

async function launch(entry: string): Promise<App> {
  const app = await open(entry, { platform: "macos", width: 1280, height: 860 });
  await app.waitFor("id:feed-composer");
  return app;
}

const shows = (app: App, part: string): boolean =>
  app.texts().map(String).some((t) => t.includes(part));

/** How often each history line is on screen. */
const lines = (app: App): number[] =>
  [`step 1 of 40`, `step 2 of 40`, `step 3 of 40`, `prompt 1 of 3`, `prompt 3 of 3`].map(
    (line) => app.texts().map(String).filter((t) => t.includes(`shop-api ${line}`)).length,
  );

const RAW = ["authenticated", "not connected to the daemon", "connection closed", "disconnected"];

function expectCalm(app: App): void {
  for (const raw of RAW) {
    expect(shows(app, raw)).toBe(false);
  }
}

test("a lost link keeps the screen, holds back Send with the reason and recovers", async () => {
  const app = await launch("./tests/test-lost-link.tsx");
  await app.waitUntil(() => shows(app, "backend"));
  await app.waitUntil(() => lines(app).every((count) => count === 1));
  await app.press("id:link-cut");
  await app.waitUntil(() => shows(app, "Sending is off until vps-hetzner is back."));
  await app.type("id:feed-composer", "hello there");
  expect(app.accessibility("id:feed-send")?.disabled).toBe(true);
  await app.waitUntil(() => shows(app, "vps-hetzner is not connected. Reconnecting…"));
  expectCalm(app);
  expect(shows(app, "backend")).toBe(true);
  expect(lines(app)).toEqual([1, 1, 1, 1, 1]);
  expect(shows(app, "Send a message to start the coordinator")).toBe(false);

  await app.press("id:link-restore");
  await app.waitUntil(() => !shows(app, "is not connected"));
  await app.waitUntil(() => app.accessibility("id:feed-send")?.disabled !== true);
  expect(app.value("id:feed-composer")).toBe("hello there");
  expect(lines(app)).toEqual([1, 1, 1, 1, 1]);
  expectCalm(app);
});

test("a project reopened during the cut shows what was read, after a reload of the list too", async () => {
  const app = await launch("./tests/test-lost-link.tsx");
  await app.waitUntil(() => shows(app, "backend"));
  await app.waitUntil(() => lines(app).every((count) => count === 1));
  await app.press("id:link-cut");
  await app.press("id:link-open-local");
  await app.waitUntil(() => shows(app, "desk step 1 of 40"));
  await app.press("id:link-reload");
  await new Promise((resolve) => setTimeout(resolve, 300));
  await app.press("id:link-open-remote");
  await app.waitUntil(() => shows(app, "Sending is off until vps-hetzner is back."));
  await app.waitUntil(() => lines(app).every((count) => count === 1));
  expect(shows(app, "backend")).toBe(true);
  expect(shows(app, "coordinator")).toBe(true);
  expect(shows(app, "Agents show when it returns")).toBe(false);
  expectCalm(app);

  await app.press("id:link-restore");
  await app.waitUntil(() => !shows(app, "Sending is off"));
  expect(lines(app)).toEqual([1, 1, 1, 1, 1]);
  expectCalm(app);
});

test("a project opened while its device is away waits calmly and then loads by itself", async () => {
  const app = await launch("./tests/test-lost-link-cold.tsx");
  await app.waitUntil(() => shows(app, "62%"));
  await app.press("id:link-cut");
  await app.press("id:link-open-remote");
  await app.waitUntil(() => shows(app, "Not connected. Agents show when it returns."));
  await app.waitUntil(() => shows(app, "vps-hetzner is not connected. Reconnecting…"));
  // neither this computer's figures, a spinner nor an empty Feed stand in for the device's
  expect(shows(app, "62%")).toBe(false);
  expect(app.layout("id:workspace-agents-loading")).toBe(null);
  expect(shows(app, "Send a message to start the coordinator")).toBe(false);
  expectCalm(app);

  await app.press("id:link-restore");
  await app.waitUntil(() => shows(app, "backend"));
  await app.waitUntil(() => shows(app, "33%"));
  expectCalm(app);
});

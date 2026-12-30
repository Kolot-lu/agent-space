import { expect, open, test } from "nsh/test";

type App = Awaited<ReturnType<typeof open>>;

const shows = (app: App, part: string): boolean =>
  app.texts().map(String).some((text) => text.includes(part));

const returnsNow = (app: App): number => {
  const text = app.texts().map(String).find((t) => t.startsWith("returns:"));
  return Number(text?.slice("returns:".length));
};

async function launch(): Promise<App> {
  const app = await open("./tests/test-resync-link.tsx", { platform: "macos", width: 600, height: 400 });
  await app.waitFor("id:push-resync");
  // The first welcome counts as the link coming up; wait for it so tests count from there.
  await app.waitUntil(() => returnsNow(app) >= 1);
  return app;
}

test("a resync event makes the views read their lists again", async () => {
  const app = await launch();
  const start = returnsNow(app);

  await app.press("id:push-resync");
  await app.waitUntil(() => shows(app, `returns:${start + 1}`));
  await app.press("id:push-resync");
  await app.waitUntil(() => shows(app, `returns:${start + 2}`));
});

test("other events do not", async () => {
  const app = await launch();
  const start = returnsNow(app);

  await app.press("id:push-other");
  await new Promise((resolve) => setTimeout(resolve, 150));

  expect(returnsNow(app)).toBe(start);
});

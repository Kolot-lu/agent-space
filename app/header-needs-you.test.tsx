import { expect, open, test } from "nsh/test";

type App = Awaited<ReturnType<typeof open>>;

const BUTTON = "id:top-bar-permissions";
const LIST = "id:combined-needs-you";

const shows = (app: App, part: string): boolean =>
  app.texts().map(String).some((t) => t.includes(part));

async function launch(entry: string, waiting: number): Promise<App> {
  const app = await open(entry, { platform: "macos", width: 1280, height: 860 });
  await app.waitUntil(() => shows(app, `badge ${waiting}`));
  await app.waitFor(BUTTON);
  expect(app.accessibility(BUTTON)?.label).toBe(`Needs you, ${waiting} waiting`);
  return app;
}

test("with no project open the header counts like the icon and opens the list", async () => {
  const app = await launch("./tests/test-needs-you-two-project.tsx", 2);
  await app.press(BUTTON);
  await app.waitFor(LIST);
  expect(shows(app, "Which port?")).toBe(true);
  expect(shows(app, "Which domain?")).toBe(true);
});

test("with items in two projects a press opens the list, not the open project", async () => {
  const app = await launch("./tests/test-needs-you-two-project.tsx", 2);
  await app.press("id:open-desk");
  await app.waitFor("id:feed-composer");
  expect(app.accessibility(BUTTON)?.label).toBe("Needs you, 2 waiting");
  await app.press(BUTTON);
  await app.waitFor(LIST);
});

test("with items only in the open project a press goes straight there", async () => {
  const app = await launch("./tests/test-needs-you-one-project.tsx", 1);
  await app.press("id:open-desk");
  await app.waitFor("id:feed-composer");
  await app.press(BUTTON);
  await app.waitFor("id:needs-you-highlighted");
  expect(app.layout(LIST)).toBe(null);
});

test("with a remote device and items elsewhere a press opens the list", async () => {
  const app = await launch("./tests/test-notify-granted.tsx", 3);
  await app.press("id:open-desk");
  await app.waitFor("id:feed-composer");
  await app.press(BUTTON);
  await app.waitFor(LIST);
});

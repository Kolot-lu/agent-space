import { expect, open, test } from "nsh/test";

type App = Awaited<ReturnType<typeof open>>;

const shows = (app: App, part: string): boolean =>
  app.texts().map(String).some((t) => t.includes(part));

async function launch(os: "default" | "granted"): Promise<App> {
  const app = await open(`./tests/test-notify-${os}.tsx`, { platform: "macos", width: 1280, height: 860 });
  await app.waitUntil(() => shows(app, "badge 3"));
  return app;
}

/** The count on the header's Needs you button. */
const headerCount = (app: App): string =>
  app.accessibility("id:top-bar-permissions")?.label ?? "";

test("the icon badge counts every connected device and follows it, like Needs you with remote devices", async () => {
  const app = await launch("granted");
  expect(headerCount(app)).toContain("3");
  await app.press("id:ask-more");
  await app.waitUntil(() => shows(app, "badge 4"));
  expect(headerCount(app)).toContain("4");
  await app.press("id:lose-device");
  await app.waitUntil(() => shows(app, "badge 2"));
  expect(headerCount(app)).toContain("2");
  await app.press("id:back-device");
  await app.waitUntil(() => shows(app, "badge 4"));
  await app.press("id:remove-device");
  // only this computer is left: the badge still counts every project of it
  await app.waitUntil(() => shows(app, "badge 2"));
  expect(shows(app, "Turn on notifications?")).toBe(false);
});

test("the first waiting item offers notifications once", async () => {
  const app = await launch("default");
  await app.waitFor("id:notify-hint");
  expect(shows(app, "asked 0")).toBe(true);
  await app.press("id:notify-hint-on");
  await app.waitFor("id:notify-hint", { state: "gone" });
  expect(shows(app, "asked 1")).toBe(true);
});

test("Not now puts the offer away without asking the system", async () => {
  const app = await launch("default");
  await app.waitFor("id:notify-hint");
  await app.press("id:notify-hint-later");
  await app.waitFor("id:notify-hint", { state: "gone" });
  expect(shows(app, "asked 0")).toBe(true);
});

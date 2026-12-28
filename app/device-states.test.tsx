import { expect, open, test } from "nsh/test";

type App = Awaited<ReturnType<typeof open>>;

const texts = (app: App): string[] => app.texts().map(String);

test("a sync note counts in words and goes away when the link drops again", async () => {
  const app = await open("./tests/synced-notes-harness.tsx", { platform: "macos", width: 720, height: 480 });
  await app.waitFor("id:device-synced-dev-vps");
  expect(texts(app)).toContain("vps reconnected · Synced 1 event");
  expect(texts(app)).toContain("laptop reconnected · 1 item needs you");
  await app.press("id:lose-link");
  await app.waitFor("id:device-synced-dev-vps", { state: "gone" });
});

test("a view-only device is shown, explained and never chosen for a new project", async () => {
  const app = await open("./tests/view-only-harness.tsx", { platform: "macos", width: 720, height: 900 });
  await app.waitFor("id:projects-create-sheet");
  await app.waitUntil(() => texts(app).includes("target this-device"));
  expect(texts(app)).toContain("vps (view only)");
  expect(texts(app)).toContain(
    "You can only look at projects on vps. Pair it again with full access to create one.",
  );
  await app.press("id:projects-create-device-this-device");
  // not a button: it cannot be pressed at all
  expect(app.accessibility("id:projects-create-device-vps")?.role).not.toBe("button");
  expect(texts(app)).toContain("target this-device");
});

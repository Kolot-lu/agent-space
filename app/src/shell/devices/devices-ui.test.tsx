import { expect, open, test } from "nsh/test";
import { appTexts } from "../../features/questions/question-test-texts";

type App = Awaited<ReturnType<typeof open>>;

async function launch(entry: string, anchor: string): Promise<App> {
  const app = await open(entry, { platform: "macos", width: 1280, height: 860 });
  await app.waitFor(anchor);
  return app;
}

const hasText = (app: App, part: string): boolean =>
  appTexts(app).some((text) => text.includes(part));

test("the switcher lists All devices, this Mac and each device with its link state", async () => {
  const app = await launch("./harness-switcher.tsx", "id:device-switcher");
  expect(hasText(app, "All devices")).toBe(true);
  await app.press("id:device-switcher");
  await app.waitFor("id:device-switcher-menu");
  expect(hasText(app, "This Mac")).toBe(true);
  expect(hasText(app, "local")).toBe(true);
  expect(hasText(app, "vps-hetzner")).toBe(true);
  expect(hasText(app, "direct P2P · 38 ms")).toBe(true);
  expect(hasText(app, "home-pc")).toBe(true);
  expect(hasText(app, "offline · 2h")).toBe(true);
  expect(hasText(app, "2 online · 1 offline")).toBe(true);
});

test("choosing a device changes the switcher label", async () => {
  const app = await launch("./harness-switcher.tsx", "id:device-switcher");
  await app.press("id:device-switcher");
  await app.press("id:device-option-dev-vps");
  await app.waitUntil(() => appTexts(app).includes("vps-hetzner"));
});

test("project rows show the device they live on in All devices", async () => {
  const app = await launch("./harness-switcher.tsx", "id:projects-device-p-vps");
  expect(app.shows("id:projects-device-p-local")).toBe(true);
  expect(app.shows("id:projects-device-p-home")).toBe(true);
  expect(hasText(app, "vps-hetzner")).toBe(true);
  // a remote path is text as given, never shortened with this laptop's home
  expect(hasText(app, "/home/deploy/shop-api")).toBe(true);
});

test("an offline device gets a banner and its agents are said to keep working", async () => {
  const app = await launch("./harness-offline.tsx", "id:device-offline-dev-home");
  expect(hasText(app, "home-pc offline since")).toBe(true);
  expect(hasText(app, "agents there keep working")).toBe(true);
});

test("a reconnect note says how many events synced and items need you", async () => {
  const app = await launch("./harness-synced.tsx", "id:device-synced-dev-vps");
  expect(hasText(app, "Synced 128 events · 2 items need you")).toBe(true);
  await app.press("id:device-synced-dismiss-dev-vps");
  await app.waitUntil(() => !app.shows("id:device-synced-dev-vps"));
});

test("the combined needs-you list shows device and project and routes to that device", async () => {
  const app = await launch("./harness-needs-you.tsx", "id:top-bar-permissions");
  // One button for every device, in the header.
  expect(app.layout("id:top-bar-permissions-count")).not.toBeNull();
  expect(app.shows("id:device-needs-you")).toBe(false);
  await app.press("id:top-bar-permissions");
  await app.waitFor("id:combined-needs-you");
  expect(hasText(app, "Run `cargo test` in shop-api")).toBe(true);
  expect(hasText(app, "Which region should the staging database use?")).toBe(true);
  expect(hasText(app, "shop-api")).toBe(true);
  await app.press("id:needs-you-all-open-dev-vps:perm:perm-1");
  await app.waitUntil(() => hasText(app, "open:dev-vps:p-vps"));
});

test("a new project on a remote device browses its folders; the laptop picker is not offered", async () => {
  const app = await launch("./harness-new-remote.tsx", "id:projects-new");
  await app.press("id:projects-new");
  await app.waitFor("id:projects-create-remote");
  expect(app.shows("id:projects-create-browse")).toBe(false);
  expect(hasText(app, "Run on device")).toBe(true);
  await app.waitFor("id:projects-create-remote-dir-shop-api");
  expect(hasText(app, "vps-hetzner: /home/deploy")).toBe(true);
  await app.press("id:projects-create-remote-dir-shop-api");
  await app.waitFor("id:projects-create-remote-up");
  await app.press("id:projects-create-remote-use");
  await app.waitFor("id:projects-create-submit");
  expect(hasText(app, "/home/deploy/shop-api")).toBe(true);
});

test("a folder can be created while browsing a remote device", async () => {
  const app = await launch("./harness-new-remote.tsx", "id:projects-new");
  await app.press("id:projects-new");
  await app.waitFor("id:projects-create-remote-dir-shop-api");

  await app.press("id:projects-create-remote-new");
  await app.press("id:projects-create-remote-new-cancel");
  await app.waitUntil(() => !app.shows("id:projects-create-remote-new-name"));

  await app.press("id:projects-create-remote-new");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:projects-create-remote-new-name"));
  expect(app.shows("id:projects-create-remote")).toBe(true);

  await app.press("id:projects-create-remote-new");
  await app.type("id:projects-create-remote-new-name", "taken\n");
  await app.waitFor("id:projects-create-remote-error");
  expect(hasText(app, "already exists")).toBe(true);
  expect(app.shows("id:projects-create-remote-new-name")).toBe(true);

  await app.press("id:projects-create-remote-new-cancel");
  await app.press("id:projects-create-remote-new");
  await app.type("id:projects-create-remote-new-name", "billing");
  await app.press("id:projects-create-remote-new-create");
  await app.waitUntil(() => hasText(app, "vps-hetzner: /home/deploy/billing"));
  expect(app.shows("id:projects-create-remote-new-name")).toBe(false);
  expect(app.shows("id:projects-create-remote-error")).toBe(false);
});

test("a new project on a remote device can clone a repo there", async () => {
  const app = await launch("./harness-new-remote.tsx", "id:projects-new");
  await app.press("id:projects-new");
  await app.waitFor("id:projects-create-remote");
  await app.press("id:projects-create-remote-mode-clone");
  await app.waitFor("id:projects-create-remote-url");
  await app.type("id:projects-create-remote-url", "https://git.example.invalid/acme/billing.git");
  await app.press("id:projects-create-remote-clone");
  await app.waitFor("id:projects-create-submit");
  expect(hasText(app, "/home/deploy/billing")).toBe(true);
});

test("the sidebar switcher opens inline with All devices, this Mac and each device", async () => {
  const app = await launch("./harness-sidebar.tsx", "id:device-switcher");
  expect(hasText(app, "All devices")).toBe(true);
  expect(hasText(app, "2 online · 1 offline")).toBe(true);
  await app.press("id:device-switcher");
  await app.waitFor("id:device-switcher-menu");
  expect(app.shows("id:device-option-all")).toBe(true);
  expect(hasText(app, "This Mac")).toBe(true);
  expect(hasText(app, "vps-hetzner")).toBe(true);
  expect(hasText(app, "home-pc")).toBe(true);
  await app.press("id:device-option-dev-vps");
  await app.waitUntil(() => !app.shows("id:device-switcher-menu"));
  expect(appTexts(app)).toContain("vps-hetzner");
});

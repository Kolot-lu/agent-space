import { expect, test } from "nsh/test";
import type { App } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

const SIZE = { width: 1280, height: 860 };
const SHOP = "id:sidebar-project-11111111-1111-4111-8111-111111111111";
const otherRow = (n: number): string =>
  `id:sidebar-project-0000000${n}-0000-4000-8000-000000000000`;

async function openShell(entry: string): Promise<App> {
  const app = await openHarness(entry, SIZE);
  await app.waitFor("id:app-sidebar-top");
  return app;
}

test("every page opens inside the sidebar shell; the top bar has no page links", async () => {
  const app = await openShell("./tests/test-shell-pages-workspace.tsx");
  await app.waitFor("id:feed-root");
  expect(app.shows("id:nav-providers")).toBe(false);
  expect(app.shows("id:nav-settings")).toBe(false);
  expect(app.shows("id:nav-commands")).toBe(false);
  expect(app.shows("id:nav-projects")).toBe(false);
  const pages: [string, string][] = [
    ["id:workspace-nav-providers", "id:providers-page-title"],
    ["id:workspace-nav-commands", "id:commands-root"],
    ["id:workspace-nav-app-settings", "id:app-settings-shell"],
    ["id:sidebar-view-all-projects", "id:projects-root"],
    ["id:workspace-nav-devices", "id:app-settings-shell"],
    ["id:workspace-nav-agents", "id:agents-page"],
    ["id:workspace-nav-feed", "id:feed-root"],
  ];
  for (const [nav, page] of pages) {
    await app.press(nav);
    await app.waitFor(page);
    expect(app.shows("id:workspace-sidebar")).toBe(true);
    expect(app.shows("id:workspace-project-nav")).toBe(true);
    expect(app.shows("id:app-sidebar-top")).toBe(true);
  }
});

test("the Providers page is not the welcome screen", async () => {
  const app = await openShell("./tests/test-shell-pages-workspace.tsx");
  await app.press("id:workspace-nav-providers");
  await app.waitFor("id:providers-page-title");
  expect(app.shows("id:providers-continue")).toBe(false);
  expect(app.shows("id:providers-welcome")).toBe(false);
  expect(app.shows("id:providers-diagnostics")).toBe(true);
  expect(app.shows("id:providers-failover")).toBe(false);
  expect(app.shows("id:settings-provider-claude-update")).toBe(true);
  expect(screenTexts(app)).not.toContain("Manage");
});

test("Diagnostics on the Providers page opens Settings Diagnostics", async () => {
  const app = await openShell("./tests/test-shell-pages-providers.tsx");
  await app.waitFor("id:providers-page-title");
  await app.press("id:providers-diagnostics");
  await app.waitFor("id:doctor-table-header");
});

test("without an open project every page still has the sidebar", async () => {
  const app = await openShell("./tests/test-shell-nav.tsx");
  await app.waitFor("id:settings-unavailable");
  expect(app.shows("id:app-sidebar")).toBe(true);
  expect(app.shows("id:workspace-project-nav")).toBe(false);
  await app.press("id:workspace-nav-providers");
  await app.waitFor("id:settings-unavailable");
  expect(app.shows("id:app-sidebar")).toBe(true);
  await app.press("id:sidebar-view-all-projects");
  await app.waitFor("id:projects-root");
  expect(app.shows("id:app-sidebar")).toBe(true);
});

test("the sidebar lists at most three projects: the open one, then recent, then newest", async () => {
  const app = await openShell("./tests/test-shell-pages-projects.tsx");
  await app.waitFor(SHOP);
  expect(app.shows(otherRow(2))).toBe(true);
  expect(app.shows(otherRow(4))).toBe(true);
  expect(app.shows(otherRow(1))).toBe(false);
  expect(app.shows(otherRow(3))).toBe(false);
  expect(app.shows("id:sidebar-view-all-projects")).toBe(true);
  const texts = screenTexts(app);
  expect(texts.indexOf("shop-api")).toBeLessThan(texts.indexOf("agent-space"));
  expect(texts.indexOf("agent-space")).toBeLessThan(texts.indexOf("docs-site"));
});

test("View all projects and the brand open the Projects page", async () => {
  const app = await openShell("./tests/test-shell-pages-workspace.tsx");
  await app.waitFor("id:feed-root");
  await app.press("id:sidebar-view-all-projects");
  await app.waitFor("id:projects-root");
  await app.press("id:workspace-nav-feed");
  await app.waitFor("id:feed-root");
  await app.press("id:workspace-brand");
  await app.waitFor("id:projects-root");
});

test("the open project's sidebar row goes back to its panes", async () => {
  const app = await openShell("./tests/test-shell-pages-projects.tsx");
  await app.waitFor("id:projects-root");
  await app.press(SHOP);
  await app.waitFor("id:feed-root");
  expect(app.shows("id:projects-root")).toBe(false);
});

test("the sidebar + opens the New project sheet", async () => {
  const app = await openShell("./tests/test-shell-pages-workspace.tsx");
  await app.press("id:sidebar-new-project");
  await app.waitFor("id:projects-root");
  await app.waitFor("id:projects-create-sheet");
});

test("the sidebar device switcher offers All devices and this device", async () => {
  const app = await openShell("./tests/test-shell-pages-none.tsx");
  expect(screenTexts(app)).toContain("All devices");
  await app.press("id:device-switcher");
  await app.waitFor("id:device-switcher-menu");
  expect(app.shows("id:device-option-all")).toBe(true);
  // this device is named after the OS ("This Mac" on macOS), hinted "local"
  expect(screenTexts(app)).toContain("local");
});

test("Gallery button and status text are hidden when not in dev mode", async () => {
  const app = await openHarness("./tests/test-chrome-prod.tsx");
  expect(app.shows("id:nav-gallery")).toBe(false);
  expect(app.shows("id:conn-status")).toBe(false);
  expect(app.shows("id:nav-providers")).toBe(false);
  expect(screenTexts(app).some((text) => text.includes("status:"))).toBe(false);
  expect(screenTexts(app).some((text) => text.includes("daemon 0.0.0"))).toBe(false);
});

test("Gallery opens inside the shell and the sidebar leads back", async () => {
  const app = await openHarness("./tests/test-shell-gallery.tsx");
  await app.waitFor("id:app-sidebar");
  await app.press("id:workspace-nav-providers");
  await app.waitFor("id:settings-unavailable");
  expect(app.shows("id:app-sidebar")).toBe(true);
});

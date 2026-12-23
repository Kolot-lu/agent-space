import { expect, open, test } from "nsh/test";

type App = Awaited<ReturnType<typeof openSettings>>;

async function openSettings() {
  const app = await open("./harness-settings.tsx", { platform: "macos", width: 1100, height: 700 });
  await app.waitFor("id:preview-settings");
  return app;
}

/** Waits until the "Saved: …" line reads `value`. */
async function savedIs(app: App, value: string) {
  await app.waitUntil(() => app.texts().some((t) => t === `Saved: ${value}`));
}

/** Types `path` into the field and presses Save. */
async function saveAs(app: App, path: string) {
  await app.waitUntil(() => app.texts().some((t) => t.startsWith("Saved:")));
  await app.clear("id:preview-browser-path");
  await app.type("id:preview-browser-path", path);
  await app.press("id:preview-browser-save");
}

const log = (app: { texts: () => string[] }): string =>
  app.texts().filter((t) => t.includes("{")).join("\n");

test("shows the saved browser path", async () => {
  const app = await openSettings();
  await app.waitFor("id:preview-browser-current");
  await savedIs(app, "/usr/bin/chromium");
});

test("saving sends the trimmed path", async () => {
  const app = await openSettings();
  await saveAs(app, "  /opt/edge/msedge ");
  await savedIs(app, "/opt/edge/msedge");
  expect(log(app)).toContain('"browser_path":"/opt/edge/msedge"');
});

test("clear sends no path and returns to automatic", async () => {
  const app = await openSettings();
  await savedIs(app, "/usr/bin/chromium");
  await app.press("id:preview-browser-clear");
  await savedIs(app, "automatic");
  expect(log(app)).toContain('{"type":"set_preview_settings"}');
});

test("a failing save shows the daemon message inline", async () => {
  const app = await openSettings();
  await saveAs(app, "/nope");
  await app.waitFor("id:preview-browser-error");
  expect(app.texts()).toContain("browser path is not an executable file");
});

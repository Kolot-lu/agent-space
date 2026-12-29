import { expect, test } from "nsh/test";
import { allTexts as texts, openShot } from "./test-support";

const log = texts;

test("ready: banner text, hint and Update now sends apply_update", async () => {
  const app = await openShot("ready", "id:update-banner");
  expect(texts(app)).toContain("Update 0.8.0 ready");
  expect(texts(app)).toContain("Installs when agents are idle.");
  await app.press("id:update-now");
  await app.waitUntil(() => log(app).includes('"apply_update","version":"0.8.0","force":false'));
});

test("ready in Manual mode has no idle hint", async () => {
  const app = await openShot("ready-manual", "id:update-banner");
  expect(texts(app)).toContain("Update 0.8.0 ready");
  expect(texts(app)).not.toContain("Installs when agents are idle.");
  expect(app.shows("id:update-now")).toBe(true);
});

test("draining: force asks to confirm, cancel update sends cancel_update", async () => {
  const app = await openShot("draining", "id:update-banner");
  expect(texts(app)).toContain("3 agents are working. Install when they finish.");
  await app.press("id:update-force");
  await app.waitFor("id:update-force-confirm");
  expect(log(app)).not.toContain('"force":true');
  await app.press("id:update-force-cancel");
  await app.waitUntil(() => !app.shows("id:update-force-confirm"));
  await app.press("id:update-force");
  await app.waitFor("id:update-force-confirm");
  await app.press("id:update-force-confirm-button");
  await app.waitUntil(() => log(app).includes('"apply_update","version":"0.8.0","force":true'));
});

test("draining: Cancel update sends cancel_update", async () => {
  const app = await openShot("draining", "id:update-banner");
  await app.press("id:update-cancel");
  await app.waitUntil(() => log(app).includes('"cancel_update"'));
});

test("force-confirm dialog names what happens to agents", async () => {
  const app = await openShot("force-confirm", "id:update-force-confirm");
  expect(texts(app)).toContain("Stop agents and update?");
});

test("downloading shows a progress bar and the percent", async () => {
  const app = await openShot("downloading", "id:update-banner");
  expect(texts(app)).toContain("Downloading update 0.8.0");
  expect(app.shows("id:update-progress")).toBe(true);
  expect(texts(app)).toContain("44%");
});

test("applying shows the three steps", async () => {
  const app = await openShot("applying", "id:update-banner");
  expect(texts(app)).toContain("Updating to 0.8.0");
  for (const step of ["Backing up", "Installing", "Restarting"]) {
    expect(texts(app)).toContain(step);
  }
});

test("applied can be dismissed", async () => {
  const app = await openShot("applied", "id:update-banner");
  expect(texts(app)).toContain("Updated to 0.8.0");
  await app.press("id:update-dismiss");
  await app.waitUntil(() => !app.shows("id:update-banner"));
});

test("applied with agents that did not resume lists a link for each", async () => {
  const app = await openShot("applied-partial", "id:update-not-resumed");
  expect(texts(app)).toContain("2 agents did not resume:");
  expect(app.shows("id:update-not-resumed-agent-b")).toBe(true);
  expect(app.shows("id:update-not-resumed-agent-c")).toBe(true);
  expect(texts(app)).toContain("Agent B");
});

test("rolled back says the previous version is back and changes are not kept", async () => {
  const app = await openShot("rolled-back", "id:update-banner");
  expect(texts(app)).toContain("Update failed, previous version restored");
  expect(texts(app)).toContain("Changes made after the update started are not kept.");
  expect(texts(app)).toContain("migration 0042_task_checkpoints failed");
});

test("failed shows the reason and that nothing was installed", async () => {
  const app = await openShot("failed", "id:update-banner");
  expect(texts(app)).toContain("Update to 0.8.0 failed");
  expect(texts(app)).toContain("Nothing was installed.");
});

test("a status error shows as a muted line", async () => {
  const app = await openShot("error-line", "id:update-error");
  expect(texts(app)).toContain("The release signature could not be verified.");
  expect(app.shows("id:update-banner")).toBe(false);
});

test("a short check error shows without a URL", async () => {
  const app = await openShot("check-error-503", "id:update-error");
  expect(texts(app)).toContain("Could not check for updates: the server answered 503");
  expect(texts(app)).not.toMatch(/https?:\/\//);
});

test("no manifest does not show the inline error line", async () => {
  const app = await openShot("check-error-none", "id:updates-harness");
  await app.waitUntil(() => !app.shows("id:update-error"));
  expect(app.shows("id:update-error")).toBe(false);
});

test("an app-only update says so and Update now never touches the daemon", async () => {
  const app = await openShot("app-only", "id:update-banner");
  expect(texts(app)).toContain("App update 0.8.0 ready");
  await app.press("id:update-now");
  expect(log(app)).not.toContain("apply_update");
});

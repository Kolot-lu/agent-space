import { expect, test } from "nsh/test";
import { allTexts as texts, openShot } from "./test-support";

test("an older daemon: its version, Update daemon, and the reconnect wait after pressing it", async () => {
  const app = await openShot("mismatch-older", "id:mismatch-update-daemon");
  await app.waitUntil(() => texts(app).includes("This device runs 0.7.4. Update it to continue."));
  await app.press("id:mismatch-update-daemon");
  expect(app.shows("id:mismatch-banner")).toBe(true);
});

test("a newer daemon asks for an app update", async () => {
  const app = await openShot("mismatch-newer", "id:mismatch-update-app");
  expect(texts(app)).toContain("Update the app to continue.");
});

test("a Full control device has an Update action that applies the update", async () => {
  const app = await openShot("device-full", "id:device-update-dev-build");
  expect(texts(app)).toContain("Daemon 0.7.4 · 0.8.0 ready");
  await app.press("id:device-update-dev-build");
  await app.waitUntil(() => texts(app).includes('"apply_update","version":"0.8.0","force":false'));
});

test("a View-only device cannot be updated", async () => {
  const app = await openShot("device-view-only", "id:device-update-dev-home");
  await expect(app.press("id:device-update-dev-home")).rejects.toMatchObject({ code: "ERR_NSH_TEST_DISABLED" });
  expect(texts(app)).not.toContain("apply_update");
});

test("an incompatible remote device explains how to update it", async () => {
  const app = await openShot("device-incompatible", "id:device-mismatch-dev-old");
  expect(texts(app)).toContain("kas update");
  expect(app.shows("id:device-update-dev-old")).toBe(false);
});

test("a remote mismatch the sidecar relays offers Update daemon instead of the fallback text", async () => {
  const app = await openShot("device-incompatible-relayed", "id:device-update-daemon-dev-old");
  await app.waitUntil(() => texts(app).includes("Daemon 0.7.4 is older than this app."));
  await app.press("id:device-update-daemon-dev-old");
  expect(texts(app)).not.toContain("kas update");
});

test("an offline device card shows the reason alone, without an update line", async () => {
  const app = await openShot("device-offline", "id:device-detail-dev-home");
  expect(texts(app)).toContain("ssh: connect to host home: Connection refused");
  expect(app.shows("id:device-update-row-dev-home")).toBe(false);
  expect(app.shows("id:device-error-dev-home")).toBe(false);
});

test("the banner for a device that can update has an Update button that applies it", async () => {
  const app = await openShot("note-ready", "id:device-update-banner-apply-dev-build");
  expect(texts(app)).toContain("Update available on");
  expect(texts(app)).toContain("0.8.0");
  await app.press("id:device-update-banner-apply-dev-build");
  await app.waitUntil(() => texts(app).includes('"apply_update","version":"0.8.0","force":false'));
});

test("the banner for a development build says it cannot update itself and shows the install command", async () => {
  const app = await openShot("note-dev-build", "id:device-update-banner-dev-build");
  expect(texts(app)).toContain("runs 0.0.0, a development build. It cannot update itself.");
  expect(texts(app)).toContain("curl -fsSL");
  expect(texts(app)).toContain("install.sh | sh");
  expect(app.shows("id:device-update-banner-apply-dev-build")).toBe(false);
});

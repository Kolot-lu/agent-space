import { expect, test } from "nsh/test";
import type { AppUpdate } from "nsh/updater";
import { wait } from "../../api/fake-client";
import { createAppUpdater, type UpdaterApi } from "./app-updater";
import { createUpdatesController } from "./controller";
import { APPLIED, DRAINING, READY, ROLLED_BACK, sampleStatus } from "./fixtures";
import { boundUpdateStore } from "./test-support";

const APP: AppUpdate = { version: "0.8.0", url: "https://example.test/a", canInstall: true, shell: false };

async function setup(initial = READY, app: AppUpdate | null = null) {
  const log: string[] = [];
  const api: UpdaterApi = {
    check: async () => app,
    download: async () => undefined,
    installOnQuit: async () => undefined,
    installAndRestart: async () => {
      log.push("installAndRestart");
    },
  };
  const updater = createAppUpdater({ api });
  await updater.check();
  const { fake, store } = await boundUpdateStore(initial);
  return { fake, store, controller: createUpdatesController({ store, app: updater }), log };
}

test("the banner follows the daemon status", async () => {
  const { fake, controller } = await setup();
  expect(controller.view()?.kind).toBe("ready");
  fake.push(DRAINING);
  await wait(10);
  expect(controller.view()?.kind).toBe("draining");
});

test("Update now applies the daemon version", async () => {
  const { fake, controller } = await setup();
  await controller.press("update_now");
  expect(fake.status().phase).toBe("applying");
  expect(fake.commandLog()).toContain('"apply_update","version":"0.8.0","force":false');
});

test("force asks first and only the confirmation sends force: true", async () => {
  const { fake, controller } = await setup(DRAINING);
  await controller.press("force");
  expect(controller.confirmForce()).toBe(true);
  expect(fake.commandLog()).not.toContain('"force":true');
  controller.cancelForce();
  expect(controller.confirmForce()).toBe(false);
  await controller.press("force");
  await controller.confirmForceUpdate();
  expect(controller.confirmForce()).toBe(false);
  expect(fake.commandLog()).toContain('"apply_update","version":"0.8.0","force":true');
});

test("Cancel update sends cancel_update and the banner goes back to ready", async () => {
  const { controller } = await setup(DRAINING);
  await controller.press("cancel");
  expect(controller.view()?.kind).toBe("ready");
});

test("dismiss hides the result", async () => {
  const { controller } = await setup(APPLIED);
  expect(controller.view()?.kind).toBe("applied");
  await controller.press("dismiss");
  expect(controller.view()).toEqual(null);
});

test("with only an app update, Update now restarts the app and sends nothing to the daemon", async () => {
  const { fake, controller, log } = await setup(sampleStatus(), APP);
  expect(controller.view()?.kind).toBe("app_ready");
  await controller.press("update_now");
  expect(log).toEqual(["installAndRestart"]);
  expect(fake.commandLog()).not.toContain("apply_update");
});

test("with both, the app installs only after the daemon reports Applied", async () => {
  const { fake, controller, log } = await setup(READY, APP);
  await controller.press("update_now");
  expect(log).toEqual([]);
  fake.push({ ...APPLIED, last_result: { ...APPLIED.last_result!, at: Math.floor(Date.now() / 1000) + 5 } });
  await wait(20);
  expect(log).toEqual(["installAndRestart"]);
});

test("a rolled back daemon update keeps the app where it is", async () => {
  const { fake, controller, log } = await setup(READY, APP);
  await controller.press("update_now");
  fake.push({ ...ROLLED_BACK, last_result: { ...ROLLED_BACK.last_result!, at: Math.floor(Date.now() / 1000) + 5 } });
  await wait(20);
  expect(log).toEqual([]);
});

test("status.error and store errors surface as the inline error", async () => {
  const { fake, controller } = await setup();
  expect(controller.error()).toEqual(null);
  fake.push({ ...READY, error: "release signature is not valid" });
  await wait(10);
  expect(controller.error()).toBe("release signature is not valid");
});

test("app check 404 does not surface an inline error", async () => {
  const updater = createAppUpdater({
    api: {
      check: async () => {
        throw new Error("https://example.test/latest.json: HTTP 404");
      },
      download: async () => undefined,
      installOnQuit: async () => undefined,
      installAndRestart: async () => undefined,
    },
  });
  await updater.check();
  const { store } = await boundUpdateStore(sampleStatus());
  const controller = createUpdatesController({ store, app: updater });
  expect(controller.error()).toBe(null);
});

test("app check 503 surfaces a short line without a URL", async () => {
  const updater = createAppUpdater({
    api: {
      check: async () => {
        throw new Error("https://example.test/latest.json: HTTP 503");
      },
      download: async () => undefined,
      installOnQuit: async () => undefined,
      installAndRestart: async () => undefined,
    },
  });
  await updater.check();
  const { store } = await boundUpdateStore(sampleStatus());
  const controller = createUpdatesController({ store, app: updater });
  expect(controller.error()).toBe("Could not check for updates: the server answered 503");
});

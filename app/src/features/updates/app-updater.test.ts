import { expect, test } from "nsh/test";
import type { AppUpdate } from "nsh/updater";
import { createAppUpdater, type UpdaterApi } from "./app-updater";

const UPDATE: AppUpdate = { version: "0.8.0", url: "https://example.test/a", canInstall: true, shell: false };

function fakeApi(found: AppUpdate | null, log: string[]): UpdaterApi {
  return {
    check: async () => {
      log.push("check");
      return found;
    },
    download: async (onProgress) => {
      log.push("download");
      onProgress(100);
    },
    installOnQuit: async () => {
      log.push("installOnQuit");
    },
    installAndRestart: async () => {
      log.push("installAndRestart");
    },
  };
}

test("a found update is downloaded and staged for install on quit", async () => {
  const log: string[] = [];
  const updater = createAppUpdater({ api: fakeApi(UPDATE, log) });
  await updater.check();
  expect(log).toEqual(["check", "download", "installOnQuit"]);
  expect(updater.update()?.version).toBe("0.8.0");
  expect(updater.stage()).toBe("staged");
});

test("installNow restarts into the staged update without downloading again", async () => {
  const log: string[] = [];
  const updater = createAppUpdater({ api: fakeApi(UPDATE, log) });
  await updater.check();
  await updater.installNow();
  expect(log).toEqual(["check", "download", "installOnQuit", "installAndRestart"]);
  expect(updater.stage()).toBe("installing");
});

test("nothing found or not installable stays idle and downloads nothing", async () => {
  const log: string[] = [];
  const none = createAppUpdater({ api: fakeApi(null, log) });
  await none.check();
  expect(none.update()).toEqual(null);
  const manual = createAppUpdater({ api: fakeApi({ ...UPDATE, canInstall: false }, log) });
  await manual.check();
  expect(log).toEqual(["check", "check"]);
  expect(manual.stage()).toBe("idle");
});

test("a failing check is quiet: it records a short error and stays idle", async () => {
  const updater = createAppUpdater({
    api: { ...fakeApi(null, []), check: async () => Promise.reject(new Error("no network")) },
  });
  await updater.check();
  expect(updater.error()).toBe("Could not check for updates: no internet connection");
  expect(updater.stage()).toBe("idle");
});

test("404 on the manifest is not an error", async () => {
  const updater = createAppUpdater({
    api: {
      ...fakeApi(null, []),
      check: async () =>
        Promise.reject(
          new Error(
            "https://github.com/Kolot-lu/agent-space/releases/latest/download/latest.json: HTTP 404",
          ),
        ),
    },
  });
  await updater.check();
  expect(updater.error()).toBe(null);
});

test("start checks now and then on the interval until stopped", async () => {
  const log: string[] = [];
  let tick: () => void = () => undefined;
  let intervalMs = 0;
  let cancelled = false;
  const updater = createAppUpdater({
    api: fakeApi(null, log),
    every: (run, ms) => {
      tick = run;
      intervalMs = ms;
      return () => {
        cancelled = true;
      };
    },
  });
  const stop = updater.start();
  await new Promise((resolve) => setTimeout(resolve, 5));
  tick();
  await new Promise((resolve) => setTimeout(resolve, 5));
  expect(log).toEqual(["check", "check"]);
  expect(intervalMs).toBe(6 * 60 * 60 * 1000);
  stop();
  expect(cancelled).toBe(true);
});

test("beforeInstall runs before installAndRestart, and a failure cancels the install", async () => {
  const log: string[] = [];
  const api = fakeApi(UPDATE, log);
  const updater = createAppUpdater({
    api,
    beforeInstall: async () => {
      log.push("beforeInstall");
    },
  });
  await updater.check();
  await updater.installNow();
  expect(log.slice(-2)).toEqual(["beforeInstall", "installAndRestart"]);

  const failed: string[] = [];
  const blocked = createAppUpdater({
    api: fakeApi(UPDATE, failed),
    beforeInstall: async () => {
      throw new Error("daemon is busy");
    },
  });
  await blocked.check();
  await blocked.installNow();
  expect(failed.includes("installAndRestart")).toBe(false);
  expect(blocked.error()).toBe("daemon is busy");
  expect(blocked.stage()).toBe("staged");
});

import { expect, test } from "nsh/test";
import { ensureDaemonRunning } from "./daemon";
import { quitChoicePath } from "./daemon-quit-pref";
import { DaemonError } from "./errors";
import { currentInstance } from "./instance";

const ISOLATED = { KAS_DEV_ISOLATED: "1", KAS_DATA_DIR: "/tmp/kas-dev", KAS_PORT: "21000" };

test("with no variables the instance is the installed one", () => {
  expect(currentInstance({})).toEqual({
    isolated: false,
    dataDir: null,
    uiPort: 7420,
    sidecarPort: 7430,
    storagePrefix: "",
  });
});

test("variables move the data dir and the ports", () => {
  expect(currentInstance(ISOLATED)).toEqual({
    isolated: true,
    dataDir: "/tmp/kas-dev",
    uiPort: 21000,
    sidecarPort: 21001,
    storagePrefix: "dev:21000:",
  });
  expect(currentInstance({ KAS_PORT: "8000" }).storagePrefix).toBe("");
});

test("settings that would reach the live daemon are refused", () => {
  const bad = [
    { KAS_PORT: "abc" },
    { KAS_PORT: "70000" },
    { ...ISOLATED, KAS_DATA_DIR: "" },
    { ...ISOLATED, KAS_PORT: "" },
    { ...ISOLATED, KAS_PORT: "7420" },
  ];
  for (const env of bad) {
    expect(() => currentInstance(env)).toThrow("KAS_");
  }
});

test("an instance with its own data dir keeps the quit choice there", () => {
  expect(quitChoicePath(currentInstance(ISOLATED))).toBe("/tmp/kas-dev/quit-choice.json");
});

test("an isolated app sends no shutdown to a daemon that rejects its token", async () => {
  let shutdowns = 0;
  for (const version of ["kas 0.0.0 (abc+200:50)\n", "kas 0.0.0"]) {
    let caught: unknown;
    try {
      await ensureDaemonRunning({
        dataDir: "/tmp/kas-dev",
        token: "t",
        isolated: true,
        isReachable: async () => true,
        run: async () => ({ code: 0, stdout: version, stderr: "" }),
        probeBuildId: async () => null,
        requestShutdown: async () => {
          shutdowns += 1;
          return "ok";
        },
        spawn: () => {
          throw new Error("should not spawn");
        },
      });
    } catch (error) {
      caught = error;
    }
    expect(caught instanceof DaemonError && caught.kind).toBe("unauthorized");
  }
  expect(shutdowns).toBe(0);
});

import { expect, test } from "nsh/test";
import { join } from "path";
import os from "os";
import process from "process";
import { defaultDaemonDataDir, ensureDaemonRunning } from "./daemon";
import { DaemonError } from "./errors";

test("defaultDaemonDataDir matches directories ProjectDirs lu/kolot/kas", () => {
  const home = os.homedir();
  const actual = defaultDaemonDataDir();
  const platform = process.platform;
  if (platform === "darwin" || platform === "macos") {
    expect(actual).toBe(join(home, "Library", "Application Support", "lu.kolot.kas"));
    return;
  }
  if (platform === "win32" || platform === "windows") {
    const appData = process.env.APPDATA ?? join(home, "AppData", "Roaming");
    expect(actual).toBe(join(appData, "kolot", "kas", "data"));
    return;
  }
  const xdg = process.env.XDG_DATA_HOME ?? join(home, ".local", "share");
  expect(actual).toBe(join(xdg, "kas"));
});

test("ensureDaemonRunning returns already_running when probe succeeds", async () => {
  const result = await ensureDaemonRunning({
    dataDir: "/tmp/kas-test-data",
    token: "t",
    isReachable: async () => true,
    spawn: () => {
      throw new Error("should not spawn");
    },
  });
  expect(result.kind).toBe("already_running");
});

test("ensureDaemonRunning spawns then waits for readiness", async () => {
  let spawned = false;
  let probes = 0;
  const result = await ensureDaemonRunning({
    dataDir: "/tmp/kas-test-data",
    token: "t",
    readyTimeoutMs: 2000,
    isReachable: async () => {
      probes += 1;
      return spawned && probes > 1;
    },
    spawn: (command, args) => {
      spawned = true;
      expect(command).toBe("kas");
      expect(args).toContain("serve");
      expect(args).toContain("--token");
      expect(args).toContain("t");
      return { pid: 42, on: () => undefined };
    },
  });
  expect(result).toEqual({ kind: "spawned", pid: 42 });
});

test("ensureDaemonRunning surfaces spawn_failed", async () => {
  let error: unknown = null;
  try {
    await ensureDaemonRunning({
      dataDir: "/tmp/kas-test-data",
      token: "t",
      isReachable: async () => false,
      spawn: () => {
        throw Object.assign(new Error("denied"), { code: "ERR_ACCESS_DENIED" });
      },
    });
  } catch (err) {
    error = err;
  }
  expect(error instanceof DaemonError).toBe(true);
  expect((error as DaemonError).kind).toBe("spawn_failed");
});

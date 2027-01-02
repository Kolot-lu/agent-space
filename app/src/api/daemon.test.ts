import { expect, test } from "nsh/test";
import { join } from "path";
import os from "os";
import process from "process";
import {
  defaultDaemonDataDir,
  ensureDaemonRunning,
  parseKasVersionBuildId,
} from "./daemon";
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

test("parseKasVersionBuildId reads parenthetical identity", () => {
  expect(parseKasVersionBuildId("kas 0.0.0 (abc123+100:50)\n")).toBe("abc123+100:50");
  expect(parseKasVersionBuildId("kas 0.0.0")).toBe(null);
});

test("ensureDaemonRunning returns already_running for same build", async () => {
  const result = await ensureDaemonRunning({
    dataDir: "/tmp/kas-test-data",
    token: "t",
    isReachable: async () => true,
    run: async () => ({ code: 0, stdout: "kas 0.0.0 (abc+100:50)\n", stderr: "" }),
    probeBuildId: async () => "abc+100:50",
    spawn: () => {
      throw new Error("should not spawn");
    },
    requestShutdown: async () => {
      throw new Error("should not shutdown");
    },
  });
  expect(result.kind).toBe("already_running");
});

test("ensureDaemonRunning restarts when build differs", async () => {
  let reachable = true;
  let shutdownCalls = 0;
  let spawned = false;
  const result = await ensureDaemonRunning({
    dataDir: "/tmp/kas-test-data",
    token: "t",
    readyTimeoutMs: 2000,
    isReachable: async () => reachable,
    run: async () => ({ code: 0, stdout: "kas 0.0.0 (abc+200:50)\n", stderr: "" }),
    probeBuildId: async () => "abc+100:50",
    requestShutdown: async () => {
      shutdownCalls += 1;
      reachable = false;
      return "ok";
    },
    spawn: (command, args) => {
      spawned = true;
      expect(command).toBe("kas");
      expect(args).toContain("serve");
      reachable = true;
      return { pid: 7, on: () => undefined };
    },
  });
  expect(shutdownCalls).toBe(1);
  expect(spawned).toBe(true);
  expect(result).toEqual({ kind: "restarted", pid: 7 });
});

/** What `work` rejects with; null when it does not. */
async function failureOf(work: () => Promise<unknown>): Promise<unknown> {
  try {
    await work();
  } catch (err) {
    return err;
  }
  return null;
}

test("the outdated daemon is stopped with force only when asked", async () => {
  const forces: boolean[] = [];
  for (const forceShutdown of [undefined, true]) {
    await ensureDaemonRunning({
      dataDir: "/tmp/kas-test-data",
      token: "t",
      isReachable: async () => true,
      run: async () => ({ code: 0, stdout: "kas 0.0.0 (abc+200:50)\n", stderr: "" }),
      probeBuildId: async () => "abc+100:50",
      requestShutdown: async (_url, _token, force) => {
        forces.push(force);
        return "busy";
      },
      forceShutdown,
    });
  }
  expect(forces).toEqual([false, true]);
});

test("ensureDaemonRunning returns outdated_busy without spawning", async () => {
  let spawned = false;
  const result = await ensureDaemonRunning({
    dataDir: "/tmp/kas-test-data",
    token: "t",
    isReachable: async () => true,
    run: async () => ({ code: 0, stdout: "kas 0.0.0 (abc+200:50)\n", stderr: "" }),
    probeBuildId: async () => "abc+100:50",
    requestShutdown: async () => "busy",
    spawn: () => {
      spawned = true;
      return { pid: 1, on: () => undefined };
    },
  });
  expect(spawned).toBe(false);
  expect(result.kind).toBe("outdated_busy");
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
      expect(args.slice(-2)).toEqual(["--started-by", "app"]);
      return { pid: 42, on: () => undefined };
    },
  });
  expect(result).toEqual({ kind: "spawned", pid: 42 });
});

test("ensureDaemonRunning surfaces spawn_failed", async () => {
  const error = await failureOf(() =>
    ensureDaemonRunning({
      dataDir: "/tmp/kas-test-data",
      token: "t",
      isReachable: async () => false,
      spawn: () => {
        throw Object.assign(new Error("denied"), { code: "ERR_ACCESS_DENIED" });
      },
    }),
  );
  expect(error instanceof DaemonError).toBe(true);
  expect((error as DaemonError).kind).toBe("spawn_failed");
});

test("ensureDaemonRunning reports daemon_missing with the install command when kas does not exist", async () => {
  const error = await failureOf(() =>
    ensureDaemonRunning({
      dataDir: "/tmp/kas-test-data",
      token: "t",
      isReachable: async () => false,
      spawn: () => {
        throw Object.assign(new Error("no such file"), { code: "ENOENT" });
      },
    }),
  );
  expect(error instanceof DaemonError).toBe(true);
  expect((error as DaemonError).kind).toBe("daemon_missing");
  expect((error as DaemonError).detail ?? "").toContain("install");
});

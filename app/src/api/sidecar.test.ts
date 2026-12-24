import { expect, test } from "nsh/test";
import { DaemonError } from "./errors";
import { ensureSidecarRunning } from "./sidecar";

test("ensureSidecarRunning reuses a reachable sidecar", async () => {
  const result = await ensureSidecarRunning({
    dataDir: "/data/kas-test",
    isReachable: async () => true,
    spawn: () => {
      throw new Error("must not spawn");
    },
  });
  expect(result.kind).toBe("already_running");
});

test("ensureSidecarRunning spawns kas connect when unreachable", async () => {
  let reachable = false;
  const calls: { command: string; args: string[] }[] = [];
  const result = await ensureSidecarRunning({
    dataDir: "/data/kas-test",
    binary: "kas",
    isReachable: async () => reachable,
    spawn: (command, args) => {
      calls.push({ command, args });
      reachable = true;
      return { pid: 4242, on: () => undefined };
    },
  });
  expect(result).toEqual({ kind: "spawned", pid: 4242 });
  expect(calls.length).toBe(1);
  expect(calls[0]!.args).toEqual([
    "connect",
    "--listen",
    "127.0.0.1:7430",
    "--data-dir",
    "/data/kas-test",
    "--exit-with-daemon",
    "127.0.0.1:7420",
  ]);
});

test("a sidecar that never answers is a typed not_reachable error", async () => {
  let caught: unknown = null;
  try {
    await ensureSidecarRunning({
      dataDir: "/data/kas-test",
      readyTimeoutMs: 50,
      isReachable: async () => false,
      spawn: () => ({ pid: 1, on: () => undefined }),
    });
  } catch (error) {
    caught = error;
  }
  expect(caught instanceof DaemonError).toBe(true);
  expect((caught as DaemonError).kind).toBe("not_reachable");
});

test("a spawn failure is a typed spawn_failed error", async () => {
  let caught: unknown = null;
  try {
    await ensureSidecarRunning({
      dataDir: "/data/kas-test",
      isReachable: async () => false,
      spawn: () => {
        throw new Error("no such binary");
      },
    });
  } catch (error) {
    caught = error;
  }
  expect((caught as DaemonError).kind).toBe("spawn_failed");
});

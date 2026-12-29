import fs from "fs/promises";
import { join } from "path";
import process from "process";
import {
  CONNECT_TOKEN_FILE,
  DEFAULT_SIDECAR_HOST,
  DEFAULT_SPAWN_READY_TIMEOUT_MS,
  DEFAULT_UI_HOST,
  DEVICES_FILE,
  defaultControlUrl,
} from "./constants";
import { daemonBinary, resolveDaemonBinary } from "./daemon-binary";
import { probeWebSocket, sleep } from "./daemon-probe";
import type { RunFn, SpawnFn } from "./daemon-types";
import { DaemonError } from "./errors";
import { currentInstance } from "./instance";

export type EnsureSidecarOptions = {
  /** Laptop data dir (devices.json, client.key, connect.token). */
  readonly dataDir: string;
  readonly binary?: string;
  readonly host?: string;
  readonly port?: number;
  readonly cwd?: string;
  readonly readyTimeoutMs?: number;
  readonly spawn?: SpawnFn;
  /** Injected `process.run` for finding the program (tests). */
  readonly run?: RunFn;
  readonly isReachable?: (url: string) => Promise<boolean>;
  readonly createSocket?: (url: string) => WebSocket;
  /** Daemon `host:port` the sidecar follows: it exits once the daemon stops. */
  readonly daemonAddress?: string;
};

export type EnsureSidecarResult =
  | { readonly kind: "already_running" }
  | { readonly kind: "spawned"; readonly pid: number | null };

/**
 * Probes the sidecar control URL (port 7430 unless `KAS_PORT` is set); when unreachable spawns
 * `kas connect --listen <host:port> --data-dir <dir>` and waits until it answers.
 * Without `binary` the program is found as the daemon's is: `KAS_BINARY`, PATH, the install
 * folder, then the copy inside the app, so an app opened from Finder starts its bundled `kas`.
 * Failures are {@link DaemonError} values for Doctor.
 */
export async function ensureSidecarRunning(
  options: EnsureSidecarOptions,
): Promise<EnsureSidecarResult> {
  const host = options.host ?? DEFAULT_SIDECAR_HOST;
  const port = options.port ?? currentInstance().sidecarPort;
  const url = defaultControlUrl(host, port);
  const probe = options.isReachable ?? ((u) => probeWebSocket(u, options.createSocket));
  if (await probe(url)) {
    return { kind: "already_running" };
  }
  const program = await sidecarProgram(options);
  const binary = program.binary;
  const spawnImpl = program.spawn;
  let child: ReturnType<SpawnFn>;
  try {
    child = spawnImpl(
      binary,
      [
        "connect",
        "--listen",
        `${host}:${port}`,
        "--data-dir",
        options.dataDir,
        "--exit-with-daemon",
        options.daemonAddress ?? `${DEFAULT_UI_HOST}:${currentInstance().uiPort}`,
      ],
      { cwd: options.cwd ?? process.dataDir ?? options.dataDir, lines: true },
    );
  } catch (error) {
    throw new DaemonError("spawn_failed", `failed to spawn ${binary} connect`, {
      cause: error,
      detail: binary,
    });
  }
  const timeoutMs = options.readyTimeoutMs ?? DEFAULT_SPAWN_READY_TIMEOUT_MS;
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (await probe(url)) {
      return { kind: "spawned", pid: child.pid };
    }
    await sleep(200);
  }
  throw new DaemonError(
    "not_reachable",
    `sidecar did not accept connections on ${url} within ${timeoutMs}ms`,
    { detail: url },
  );
}

async function sidecarProgram(
  options: EnsureSidecarOptions,
): Promise<{ binary: string; spawn: SpawnFn }> {
  const spawn = options.spawn ?? (process.spawn as SpawnFn);
  if (options.binary !== undefined) {
    return { binary: options.binary, spawn };
  }
  const { options: found } = await resolveDaemonBinary({
    dataDir: options.dataDir,
    token: "",
    spawn,
    run: options.run,
  });
  return { binary: daemonBinary(found), spawn: found.spawn ?? spawn };
}

/** Reads `connect.token` written by the sidecar; never creates or logs it. */
export async function readSidecarToken(dataDir: string): Promise<string> {
  const path = join(dataDir, CONNECT_TOKEN_FILE);
  try {
    const token = (await fs.readFile(path, "utf8")).trim();
    if (token.length > 0) {
      return token;
    }
  } catch (error) {
    throw new DaemonError("token_io", "could not read the sidecar token", {
      cause: error,
      detail: path,
    });
  }
  throw new DaemonError("token_io", "the sidecar token file is empty", { detail: path });
}

/** True when `devices.json` lists at least one device (decides whether to start the sidecar). */
export async function hasStoredDevices(dataDir: string): Promise<boolean> {
  try {
    const parsed: unknown = JSON.parse(await fs.readFile(join(dataDir, DEVICES_FILE), "utf8"));
    const list = Array.isArray(parsed)
      ? parsed
      : ((parsed as { devices?: unknown } | null)?.devices ?? []);
    return Array.isArray(list) && list.length > 0;
  } catch {
    return false;
  }
}

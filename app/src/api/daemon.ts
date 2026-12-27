import process from "process";
import {
  DEFAULT_SPAWN_READY_TIMEOUT_MS,
  DEFAULT_UI_HOST,
  defaultUiUrl,
} from "./constants";
import {
  daemonBinary,
  daemonMissingError,
  isMissingProgram,
  resolveDaemonBinary,
} from "./daemon-binary";
import { DaemonError } from "./errors";
import { parseKasVersionBuildId } from "./daemon-identity";
import { defaultDaemonDataDir, loadOrCreateUiToken } from "./daemon-paths";
import { probeWebSocket, sleep } from "./daemon-probe";
import { currentInstance } from "./instance";
import { ensureCurrentBuild } from "./daemon-restart";
import type {
  EnsureDaemonOptions,
  EnsureDaemonResult,
  RunFn,
  SpawnFn,
} from "./daemon-types";

export type { EnsureDaemonOptions, EnsureDaemonResult, RunFn, SpawnFn };
export { defaultDaemonDataDir, loadOrCreateUiToken, parseKasVersionBuildId };

/**
 * If the UI WebSocket is not reachable, spawns `kas serve` with the shared token.
 * When a reachable daemon reports a different build id than the local `kas` binary,
 * asks it to shut down and starts the current one (or returns `outdated_busy`).
 * Failures are {@link DaemonError} for Doctor.
 */
export async function ensureDaemonRunning(
  given: EnsureDaemonOptions,
): Promise<EnsureDaemonResult> {
  const { options, source } = await resolveDaemonBinary(given);
  given.onSource?.(source);
  const host = options.host ?? DEFAULT_UI_HOST;
  const port = options.port ?? currentInstance().uiPort;
  const url = defaultUiUrl(host, port);
  const binary = daemonBinary(options);
  const probe = options.isReachable ?? ((u) => probeWebSocket(u, options.createSocket));
  if (await probe(url)) {
    return ensureCurrentBuild(url, binary, options, spawnAndWait);
  }
  return spawnAndWait(binary, host, port, url, options);
}

async function spawnAndWait(
  binary: string,
  host: string,
  port: number,
  url: string,
  options: EnsureDaemonOptions,
): Promise<EnsureDaemonResult> {
  const cwd = options.cwd ?? process.dataDir ?? options.dataDir;
  const spawnImpl = options.spawn ?? (process.spawn as SpawnFn);
  const probe = options.isReachable ?? ((u) => probeWebSocket(u, options.createSocket));
  const args = [
    "serve",
    "--bind",
    `${host}:${port}`,
    "--token",
    options.token,
    "--data-dir",
    options.dataDir,
    // The daemon moves to its own process group, so quitting the app does not kill it; the
    // app stops it on quit, and it stops by itself after a quiet period with no app.
    "--started-by",
    "app",
  ];
  let child: ReturnType<SpawnFn>;
  try {
    child = spawnImpl(binary, args, { cwd, lines: true });
  } catch (error) {
    if (isMissingProgram(error)) {
      throw daemonMissingError(binary, error);
    }
    throw new DaemonError("spawn_failed", `failed to spawn ${binary}`, {
      cause: error,
      detail: binary,
    });
  }
  const readyTimeoutMs = options.readyTimeoutMs ?? DEFAULT_SPAWN_READY_TIMEOUT_MS;
  const deadline = Date.now() + readyTimeoutMs;
  while (Date.now() < deadline) {
    if (await probe(url)) {
      return { kind: "spawned", pid: child.pid };
    }
    await sleep(200);
  }
  throw new DaemonError(
    "not_reachable",
    `daemon did not accept connections on ${url} within ${readyTimeoutMs}ms`,
    { detail: url },
  );
}

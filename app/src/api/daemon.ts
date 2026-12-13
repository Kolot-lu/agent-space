import fs from "fs/promises";
import { join } from "path";
import process from "process";
import os from "os";
import {
  DEFAULT_SPAWN_READY_TIMEOUT_MS,
  DEFAULT_UI_HOST,
  DEFAULT_UI_PORT,
  UI_TOKEN_FILE,
  defaultUiUrl,
} from "./constants";
import { DaemonError } from "./errors";

export type SpawnFn = (
  command: string,
  args: string[],
  options?: { cwd?: string; lines?: boolean },
) => { pid: number | null; on: (event: string, handler: (...args: unknown[]) => void) => unknown };

export type EnsureDaemonOptions = {
  /** Daemon binary; default `kas` (must match `capabilities.process.execute`). */
  binary?: string;
  host?: string;
  port?: number;
  /** Directory for SQLite + `ui.token` (same layout as `kas-daemon` data dir). */
  dataDir: string;
  /** UI auth token passed as `--token` when spawning. */
  token: string;
  /** Working directory for the child (must sit under an `fs.write` root). */
  cwd?: string;
  readyTimeoutMs?: number;
  /** Injected for tests. */
  spawn?: SpawnFn;
  /** Injected probe; default tries a short WebSocket open. */
  isReachable?: (url: string) => Promise<boolean>;
  createSocket?: (url: string) => WebSocket;
};

export type EnsureDaemonResult =
  | { kind: "already_running" }
  | { kind: "spawned"; pid: number | null };

/**
 * Resolves the OS data directory used by `kas-daemon::default_data_dir`
 * (`directories` ProjectDirs "lu", "kolot", "kas").
 *
 * Paths (must match the `directories` crate):
 * - macOS: `$HOME/Library/Application Support/lu.kolot.kas`
 * - Linux: `$XDG_DATA_HOME/kas` or `$HOME/.local/share/kas`
 * - Windows: `%APPDATA%\\kolot\\kas\\data`
 */
export function defaultDaemonDataDir(): string {
  const home = os.homedir();
  const platform = process.platform;
  if (platform === "macos" || platform === "darwin") {
    return join(home, "Library", "Application Support", "lu.kolot.kas");
  }
  if (platform === "windows" || platform === "win32") {
    const appData = process.env.APPDATA ?? join(home, "AppData", "Roaming");
    return join(appData, "kolot", "kas", "data");
  }
  const xdg = process.env.XDG_DATA_HOME ?? join(home, ".local", "share");
  return join(xdg, "kas");
}

/**
 * Reads `{dataDir}/ui.token`, or creates a random token file.
 * The daemon must be started with the same `--token` (or env) until it persists the file itself.
 */
export async function loadOrCreateUiToken(dataDir: string): Promise<string> {
  const path = join(dataDir, UI_TOKEN_FILE);
  try {
    const existing = (await fs.readFile(path, "utf8")).trim();
    if (existing.length > 0) {
      return existing;
    }
  } catch (error) {
    if (!isNotFound(error)) {
      throw new DaemonError("token_io", `failed to read UI token at ${path}`, {
        cause: error,
        detail: path,
      });
    }
  }
  const token = createToken();
  try {
    await fs.mkdir(dataDir, { recursive: true });
    await fs.writeFile(path, `${token}\n`);
  } catch (error) {
    throw new DaemonError("token_io", `failed to write UI token at ${path}`, {
      cause: error,
      detail: path,
    });
  }
  return token;
}

/**
 * If the UI WebSocket is not reachable, spawns `kas serve` with the shared token.
 * Failures are {@link DaemonError} for Doctor.
 */
export async function ensureDaemonRunning(
  options: EnsureDaemonOptions,
): Promise<EnsureDaemonResult> {
  const host = options.host ?? DEFAULT_UI_HOST;
  const port = options.port ?? DEFAULT_UI_PORT;
  const url = defaultUiUrl(host, port);
  const probe = options.isReachable ?? ((u) => probeWebSocket(u, options.createSocket));
  if (await probe(url)) {
    return { kind: "already_running" };
  }
  const binary = options.binary ?? process.env.KAS_BINARY ?? "kas";
  const cwd = options.cwd ?? process.dataDir ?? options.dataDir;
  const spawnImpl = options.spawn ?? (process.spawn as SpawnFn);
  const args = [
    "serve",
    "--bind",
    `${host}:${port}`,
    "--token",
    options.token,
    "--data-dir",
    options.dataDir,
  ];
  let child: ReturnType<SpawnFn>;
  try {
    child = spawnImpl(binary, args, { cwd, lines: true });
  } catch (error) {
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

async function probeWebSocket(
  url: string,
  createSocket: ((url: string) => WebSocket) | undefined,
): Promise<boolean> {
  const factory = createSocket ?? ((u: string) => new WebSocket(u));
  return new Promise((resolve) => {
    let settled = false;
    let socket: WebSocket;
    try {
      socket = factory(url);
    } catch {
      resolve(false);
      return;
    }
    const finish = (ok: boolean): void => {
      if (settled) {
        return;
      }
      settled = true;
      try {
        socket.close();
      } catch {
        // ignore
      }
      resolve(ok);
    };
    const timer = setTimeout(() => finish(false), 800);
    socket.addEventListener("open", () => {
      clearTimeout(timer);
      finish(true);
    });
    socket.addEventListener("error", () => {
      clearTimeout(timer);
      finish(false);
    });
    socket.addEventListener("close", () => {
      clearTimeout(timer);
      if (!settled) {
        finish(false);
      }
    });
  });
}

function createToken(): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return crypto.randomUUID();
  }
  const bytes = new Uint8Array(16);
  for (let i = 0; i < bytes.length; i += 1) {
    bytes[i] = Math.floor(Math.random() * 256);
  }
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

function isNotFound(error: unknown): boolean {
  return (
    typeof error === "object" &&
    error !== null &&
    "code" in error &&
    (error as { code?: string }).code === "ENOENT"
  );
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

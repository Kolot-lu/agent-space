import fs from "fs/promises";
import { join } from "path";
import process from "process";
import os from "os";
import { UI_TOKEN_FILE } from "./constants";
import { DaemonError } from "./errors";
import { currentInstance } from "./instance";

/**
 * The data directory of this instance: `KAS_DATA_DIR`, else the OS data directory used by `kas-daemon::default_data_dir`
 * (`directories` ProjectDirs "lu", "kolot", "kas").
 *
 * Paths (must match the `directories` crate):
 * - macOS: `$HOME/Library/Application Support/lu.kolot.kas`
 * - Linux: `$XDG_DATA_HOME/kas` or `$HOME/.local/share/kas`
 * - Windows: `%APPDATA%\\kolot\\kas\\data`
 */
export function defaultDaemonDataDir(): string {
  const override = currentInstance().dataDir;
  if (override !== null) {
    return override;
  }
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

import process from "process";
import { DaemonError } from "./errors";
import type { EnsureDaemonOptions, RunFn, SpawnFn } from "./daemon-types";

/** Latest-release install scripts; they verify the download against SHA256SUMS. */
const RELEASE_URL = "https://github.com/Kolot-lu/agent-space/releases/latest/download";

/**
 * The program that starts the daemon: an explicit option, then `KAS_BINARY`, then `kas` from PATH.
 * This is the one place that decides which `kas` the app runs; a further source goes here.
 */
export function daemonBinary(options: Pick<EnsureDaemonOptions, "binary">): string {
  return options.binary ?? process.env.KAS_BINARY ?? "kas";
}

/** True for a `process.platform` value of Windows. */
export function isWindows(platform: string): boolean {
  return platform === "windows" || platform === "win32";
}

/** The one-line install command for `platform` (a `process.platform` value). */
export function installCommand(platform: string): string {
  if (isWindows(platform)) {
    return `irm ${RELEASE_URL}/install.ps1 | iex`;
  }
  return `curl -fsSL ${RELEASE_URL}/install.sh | sh`;
}

/** True when starting a program failed because it does not exist. */
export function isMissingProgram(error: unknown): boolean {
  return (
    typeof error === "object" &&
    error !== null &&
    (error as { code?: unknown }).code === "ENOENT"
  );
}

/** The error for a daemon program that is not installed; `detail` carries the install command. */
export function daemonMissingError(binary: string, cause: unknown): DaemonError {
  return new DaemonError("daemon_missing", `the daemon program \`${binary}\` was not found`, {
    cause,
    detail: installCommand(process.platform),
  });
}

/** Where `install.sh` puts `kas` (`$HOME` is expanded by the shell, not by the app). */
const DEFAULT_INSTALL_PATH = '"$HOME/.local/bin/kas"';
const SHELL = "/bin/sh";


/**
 * Resolves which `kas` to run: an explicit binary or `KAS_BINARY` as given; else `kas` from PATH;
 * else the install script's default folder, which an app started from the Dock or Finder does not
 * have on its PATH. The folder is reached through `/bin/sh` because `capabilities.process.execute`
 * takes only exact names or absolute paths (no `$HOME`). Nothing found leaves the options as they
 * are, so the spawn fails with the missing-program error. Windows has no such fallback yet.
 */
export async function withFallbackBinary(
  options: EnsureDaemonOptions,
  platform: string = process.platform,
): Promise<EnsureDaemonOptions> {
  if (daemonBinary(options) !== "kas" || isWindows(platform)) {
    return options;
  }
  const run =
    options.run ??
    ((command, args, runOptions) =>
      (process as unknown as { run: RunFn }).run(command, args, runOptions));
  try {
    await run("kas", ["--version"], { timeoutMs: 5_000 });
    return options;
  } catch (error) {
    if (!isMissingProgram(error)) {
      return options;
    }
  }
  try {
    const probe = await run(SHELL, ["-c", `test -x ${DEFAULT_INSTALL_PATH}`], { timeoutMs: 5_000 });
    if (probe.code !== 0) {
      return options;
    }
  } catch {
    return options;
  }
  const viaShell = (args: string[]): string[] => [
    "-c",
    `exec ${DEFAULT_INSTALL_PATH} "$@"`,
    "sh",
    ...args,
  ];
  const spawn = options.spawn ?? (process.spawn as SpawnFn);
  return {
    ...options,
    run: (command, args, runOptions) =>
      command === "kas" ? run(SHELL, viaShell(args), runOptions) : run(command, args, runOptions),
    spawn: (command, args, spawnOptions) =>
      command === "kas"
        ? spawn(SHELL, viaShell(args), spawnOptions)
        : spawn(command, args, spawnOptions),
  };
}

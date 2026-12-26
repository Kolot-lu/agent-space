import process from "process";
import { DaemonError } from "./errors";
import type { DaemonSource, EnsureDaemonOptions, RunFn, SpawnFn } from "./daemon-types";

/** Latest-release install scripts; they verify the download against SHA256SUMS. */
const RELEASE_URL = "https://github.com/Kolot-lu/agent-space/releases/latest/download";

/**
 * The program that starts the daemon: an explicit option, then `KAS_BINARY`, then `kas` from PATH.
 * `withFallbackBinary` adds the last two sources (install folder, bundled copy) when PATH has none.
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

/** The `kas` the package ships (an nsh asset program; `ENOENT` when the app does not carry it). */
export function bundledProgram(platform: string = process.platform): string {
  return isWindows(platform) ? "asset:/bundled/kas.exe" : "asset:/bundled/kas";
}

/**
 * The bundled daemon sits inside the app folder; on Windows its `kas.exe` cannot be replaced
 * while it runs, so the app stops it before it installs its own update.
 */
export function mustStopBeforeAppInstall(source: DaemonSource | null, platform: string): boolean {
  return source === "bundled" && isWindows(platform);
}

/** Where `install.sh` puts `kas` (`$HOME` is expanded by the shell, not by the app). */
const DEFAULT_INSTALL_PATH = '"$HOME/.local/bin/kas"';
const SHELL = "/bin/sh";

function defaultRun(options: EnsureDaemonOptions): RunFn {
  return (
    options.run ??
    ((command, args, runOptions) =>
      (process as unknown as { run: RunFn }).run(command, args, runOptions))
  );
}

/** True when `run` can start `command` (`--version` exits, or fails for a reason other than ENOENT). */
async function isPresent(run: RunFn, command: string): Promise<boolean | "other"> {
  try {
    await run(command, ["--version"], { timeoutMs: 5_000 });
    return true;
  } catch (error) {
    return isMissingProgram(error) ? false : "other";
  }
}

/**
 * Resolves which `kas` to run: an explicit binary or `KAS_BINARY` as given (never replaced); else
 * `kas` from PATH; else the install script's default folder, which an app started from the Dock
 * or Finder does not have on its PATH (reached through `/bin/sh`, because
 * `capabilities.process.execute` takes only exact names or absolute paths, no `$HOME`); else the
 * copy the package ships. Nothing found leaves the options as they are, so the spawn fails with
 * the missing-program error. The install-folder step does not exist on Windows.
 */
export async function withFallbackBinary(
  options: EnsureDaemonOptions,
  platform: string = process.platform,
): Promise<EnsureDaemonOptions> {
  return (await resolveDaemonBinary(options, platform)).options;
}

/** {@link withFallbackBinary} plus the source the choice came from. */
export async function resolveDaemonBinary(
  options: EnsureDaemonOptions,
  platform: string = process.platform,
): Promise<{ options: EnsureDaemonOptions; source: DaemonSource }> {
  if (daemonBinary(options) !== "kas") {
    return { options, source: "env" };
  }
  const run = defaultRun(options);
  if ((await isPresent(run, "kas")) !== false) {
    return { options, source: "path" };
  }
  if (!isWindows(platform)) {
    const viaFolder = await installFolderOptions(options, run);
    if (viaFolder !== null) {
      return { options: viaFolder, source: "install_folder" };
    }
  }
  const bundled = bundledProgram(platform);
  if ((await isPresent(run, bundled)) === true) {
    return { options: { ...options, binary: bundled }, source: "bundled" };
  }
  return { options, source: "path" };
}

async function installFolderOptions(
  options: EnsureDaemonOptions,
  run: RunFn,
): Promise<EnsureDaemonOptions | null> {
  try {
    const probe = await run(SHELL, ["-c", `test -x ${DEFAULT_INSTALL_PATH}`], { timeoutMs: 5_000 });
    if (probe.code !== 0) {
      return null;
    }
  } catch {
    return null;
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

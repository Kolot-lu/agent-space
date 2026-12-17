import os from "os";

/**
 * Shortens an absolute path with `~/` when it sits under the home directory.
 */
export function displayHomePath(absolutePath: string): string {
  const home = os.homedir();
  if (home !== "" && (absolutePath === home || absolutePath.startsWith(`${home}/`))) {
    return `~${absolutePath.slice(home.length)}`;
  }
  return absolutePath;
}

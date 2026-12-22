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

/**
 * Path text for a project root. A path from a remote device is shown as given
 * (it means nothing on this laptop, so `~` shortening would be wrong).
 */
export function displayProjectPath(root: string, remoteDevice?: string): string {
  return remoteDevice == null ? displayHomePath(root) : root;
}

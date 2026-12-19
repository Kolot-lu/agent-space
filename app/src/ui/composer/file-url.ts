/**
 * Turns a `file:` URL (or a plain absolute path) into a filesystem path.
 */
export function pathFromFileUrl(uri: string): string | null {
  const trimmed = uri.trim();
  if (trimmed === "") {
    return null;
  }
  if (trimmed.startsWith("file:")) {
    try {
      const url = new URL(trimmed);
      return decodeURIComponent(url.pathname);
    } catch {
      return null;
    }
  }
  if (trimmed.startsWith("/") || /^[A-Za-z]:[\\/]/.test(trimmed)) {
    return trimmed;
  }
  return null;
}

/**
 * Last path segment, used as the attachment display name.
 */
export function fileNameFromPath(path: string): string {
  const parts = path.split(/[/\\]/).filter((part) => part !== "");
  return parts[parts.length - 1] ?? path;
}

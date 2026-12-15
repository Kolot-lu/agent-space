/**
 * Shortens a filesystem path for confirmation copy: keeps the ends, ellipsis in the middle.
 */
export function middleTruncatePath(path: string, maxLength: number = 56): string {
  if (path.length <= maxLength) {
    return path;
  }
  if (maxLength < 3) {
    return path.slice(0, maxLength);
  }
  const keep = maxLength - 1;
  const head = Math.ceil(keep / 2);
  const tail = Math.floor(keep / 2);
  return `${path.slice(0, head)}…${path.slice(path.length - tail)}`;
}

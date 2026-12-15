import { folderBaseName } from "../project-paths";

/**
 * Whether choosing a new folder should replace the name field.
 * User edits win: re-fill only when the name is empty or still the previous auto-fill.
 */
export function shouldPrefillName(
  currentName: string,
  previousAutoName: string | null,
): boolean {
  const trimmed = currentName.trim();
  if (trimmed === "") {
    return true;
  }
  if (previousAutoName == null) {
    return false;
  }
  return trimmed === previousAutoName;
}

/**
 * Folder basename used as the default project name.
 */
export function autoNameFromPath(path: string): string {
  return folderBaseName(path);
}

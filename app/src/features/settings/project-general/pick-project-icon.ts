import { FolderPicker } from "folder-picker";

/**
 * Opens a file dialog and returns an absolute PNG/JPG path, or `null` when cancelled.
 */
export type PickProjectIconFn = (title?: string) => Promise<string | null>;

/**
 * Default image picker used by project General settings.
 */
export function defaultPickProjectIcon(title?: string): Promise<string | null> {
  return FolderPicker.pickImageFile(title ?? null);
}

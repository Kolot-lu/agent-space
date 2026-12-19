import { FolderPicker } from "folder-picker";

/**
 * Opens the native multi-file dialog and returns absolute paths.
 * Empty when the user cancels.
 */
export type PickChatFilesFn = (title?: string) => Promise<readonly string[]>;

/**
 * Default picker used by the agent chat paperclip.
 */
export function defaultPickChatFiles(
  title?: string,
): Promise<readonly string[]> {
  return FolderPicker.pickFiles(title ?? null);
}

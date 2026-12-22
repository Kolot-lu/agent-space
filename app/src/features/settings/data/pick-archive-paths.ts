import { FolderPicker } from "folder-picker";

/** Native folder dialog; `null` when the user cancels. */
export function defaultPickFolder(title?: string): Promise<string | null> {
  return FolderPicker.pickFolder(title ?? null);
}

/** Native file dialog; empty when the user cancels. */
export function defaultPickFiles(title?: string): Promise<readonly string[]> {
  return FolderPicker.pickFiles(title ?? null);
}

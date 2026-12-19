import { Clipboard } from "nsh";
import { readClipboardMedia } from "./clipboard-media";
import type { ComposerEditor } from "./editor";

export type ComposerPasteHandlers = {
  readonly onPasteImage?: (
    bytes: Uint8Array,
    mime: string,
  ) => void | Promise<void>;
  readonly onPasteFiles?: (paths: readonly string[]) => void | Promise<void>;
};

/**
 * Tries image / file clipboard paste, then falls back to smart text paste.
 * Returns true when media was consumed.
 */
export async function pasteComposerClipboard(
  session: ComposerEditor,
  handlers: ComposerPasteHandlers,
): Promise<boolean> {
  if (handlers.onPasteImage == null && handlers.onPasteFiles == null) {
    return false;
  }
  const media = await readClipboardMedia();
  if (media.kind === "image" && handlers.onPasteImage != null) {
    await handlers.onPasteImage(media.bytes, media.mime);
    return true;
  }
  if (media.kind === "files" && handlers.onPasteFiles != null) {
    await handlers.onPasteFiles(media.paths);
    return true;
  }
  const text = await Clipboard.readText();
  session.pasteSmart(text);
  return false;
}

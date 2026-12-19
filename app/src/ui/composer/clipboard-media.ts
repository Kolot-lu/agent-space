import { Clipboard } from "nsh";
import { pathFromFileUrl } from "./file-url";

export type ClipboardMedia =
  | { readonly kind: "image"; readonly bytes: Uint8Array; readonly mime: string }
  | { readonly kind: "files"; readonly paths: readonly string[] }
  | { readonly kind: "none" };

/**
 * Reads a pasted screenshot or copied files. Text-only clipboards return none
 * so the composer can keep its smart-paste path.
 */
export async function readClipboardMedia(): Promise<ClipboardMedia> {
  try {
    if (await Clipboard.hasImage()) {
      const image = await Clipboard.readImage();
      if (image != null) {
        const response = await fetch(image.url);
        const buffer = await response.arrayBuffer();
        const mime = response.headers.get("content-type") ?? "image/png";
        return {
          kind: "image",
          bytes: new Uint8Array(buffer),
          mime: mime.startsWith("image/") ? mime : "image/png",
        };
      }
    }
  } catch {
    // Headless tests and platforms without image clipboard fall through.
  }
  try {
    const uris = await Clipboard.readFiles();
    const paths = uris
      .map((uri) => pathFromFileUrl(uri))
      .filter((path): path is string => path != null);
    if (paths.length > 0) {
      return { kind: "files", paths };
    }
  } catch {
    // Same as image: ignore unavailable clipboard files.
  }
  return { kind: "none" };
}

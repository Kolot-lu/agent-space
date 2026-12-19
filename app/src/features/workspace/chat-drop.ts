import { fileNameFromPath, pathFromFileUrl } from "../../ui/composer";

export type DropPreview = {
  readonly paths: readonly string[];
  readonly names: readonly string[];
};

/**
 * Paths and display names from a file-drag event.
 */
export function dropPreviewFromUris(uris: readonly string[]): DropPreview {
  const paths: string[] = [];
  const names: string[] = [];
  for (const uri of uris) {
    const path = pathFromFileUrl(uri);
    if (path == null) {
      continue;
    }
    paths.push(path);
    names.push(fileNameFromPath(path));
  }
  return { paths, names };
}

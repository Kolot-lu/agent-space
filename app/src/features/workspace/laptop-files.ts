import { FolderPicker } from "folder-picker";
import { base64ToBytes, bytesToBase64, type LaptopFile, type LaptopFiles } from "../../api";

/**
 * Reads files on this laptop for chunked upload through the native helpers
 * (`fs/promises` cannot read at an offset): 1 MiB blocks, never the whole file.
 */
export const laptopFiles: LaptopFiles = {
  size: (path) => FolderPicker.fileSize(path),
  async open(path: string): Promise<LaptopFile> {
    const [size, sha256] = await Promise.all([FolderPicker.fileSize(path), FolderPicker.sha256File(path)]);
    return {
      source: {
        size,
        sha256,
        read: async (offset, len) => base64ToBytes(await FolderPicker.readFileChunk(path, offset, len)),
      },
      close: async () => undefined,
    };
  },
};

/** Laptop file operations a download needs; tests inject fakes. */
export type DownloadFiles = {
  /** Native save dialog; `null` when cancelled. */
  pickSavePath(name: string): Promise<string | null>;
  /** Opens the partial file for writing at offsets (created, not truncated). */
  openPart(path: string): Promise<{ write(offset: number, bytes: Uint8Array): Promise<void>; close(): Promise<void> }>;
  sha256(path: string): Promise<string>;
  /** Moves `from` over `to`. */
  rename(from: string, to: string): Promise<void>;
  /** Deletes a file, ignoring a missing one. */
  remove(path: string): Promise<void>;
};

/** The real {@link DownloadFiles}: native save dialog and chunk writes. */
export const laptopDownloadFiles: DownloadFiles = {
  pickSavePath: (name) => FolderPicker.pickSavePath("Save attachment", name),
  async openPart(path) {
    // A fresh download starts from nothing, whatever an earlier try left behind.
    await FolderPicker.removeFile(path);
    return {
      write: (offset, bytes) => FolderPicker.writeFileChunk(path, offset, bytesToBase64(bytes)),
      close: async () => undefined,
    };
  },
  sha256: (path) => FolderPicker.sha256File(path),
  rename: (from, to) => FolderPicker.renameFile(from, to),
  remove: (path) => FolderPicker.removeFile(path),
};

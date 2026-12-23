import { downloadChunked, errorMessage, isAbortError, type DaemonClient } from "../../api";
import type { AttachmentDto } from "../../generated";
import type { AttachmentDownloadState as DownloadState } from "../../ui";
import type { DownloadFiles } from "./laptop-files";

/**
 * Saves a remote attachment on this laptop: asks where, writes `<path>.part`
 * chunk by chunk, checks the sha256, renames it into place. Reports every step
 * through `onState`; a cancelled dialog reports nothing.
 */
export async function downloadAttachment(
  client: DaemonClient,
  item: AttachmentDto,
  files: DownloadFiles,
  onState: (state: DownloadState | null) => void,
): Promise<void> {
  let part: string | null = null;
  try {
    const target = await files.pickSavePath(item.name);
    if (target == null) {
      return;
    }
    onState({ phase: "downloading", percent: null });
    const partPath = `${target}.part`;
    part = partPath;
    const out = await files.openPart(partPath);
    try {
      await downloadChunked(client, { type: "attachment", id: item.id }, out, {
        sha256: async () => {
          await out.close();
          return files.sha256(partPath);
        },
        onProgress: (done, size) =>
          onState({
            phase: "downloading",
            percent: size <= 0 ? 100 : Math.min(100, Math.floor((done / size) * 100)),
          }),
      });
    } finally {
      await out.close().catch(() => undefined);
    }
    await files.rename(partPath, target);
    part = null;
    onState({ phase: "saved" });
  } catch (err) {
    onState(isAbortError(err) ? null : { phase: "error", message: errorMessage(err) });
  } finally {
    if (part != null) {
      await files.remove(part).catch(() => undefined);
    }
  }
}

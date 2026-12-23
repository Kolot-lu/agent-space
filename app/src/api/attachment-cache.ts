import type { AttachmentDto, AttachmentId } from "../generated";
import type { DaemonClient } from "./client";
import { getAttachmentContent, getAttachments } from "./attachments";

/**
 * In-memory attachment metadata and image data-URLs, keyed by id.
 */
export type AttachmentCache = {
  /** The daemon client the cache reads from (also used to download attachments). */
  client: DaemonClient;
  /** Metadata for `ids`, fetching any that are not cached yet. */
  getMeta: (ids: readonly AttachmentId[]) => Promise<AttachmentDto[]>;
  /** `data:` URL for an image attachment, or `null` when preview failed. */
  getImageSrc: (id: AttachmentId) => Promise<string | null>;
};

/**
 * Builds a per-session cache. Pass the same instance to every transcript
 * that shows attachment chips or thumbnails.
 */
export function createAttachmentCache(client: DaemonClient): AttachmentCache {
  const meta = new Map<AttachmentId, AttachmentDto>();
  const images = new Map<AttachmentId, Promise<string | null>>();

  async function getMeta(
    ids: readonly AttachmentId[],
  ): Promise<AttachmentDto[]> {
    const missing = ids.filter((id) => !meta.has(id));
    if (missing.length > 0) {
      const loaded = await getAttachments(client, missing);
      for (const item of loaded) {
        meta.set(item.id, item);
      }
    }
    const result: AttachmentDto[] = [];
    for (const id of ids) {
      const item = meta.get(id);
      if (item != null) {
        result.push(item);
      }
    }
    return result;
  }

  function getImageSrc(id: AttachmentId): Promise<string | null> {
    const hit = images.get(id);
    if (hit != null) {
      return hit;
    }
    const load = getAttachmentContent(client, id)
      .then((content) => `data:${content.mime};base64,${content.data_base64}`)
      .catch(() => null);
    images.set(id, load);
    return load;
  }

  return { client, getMeta, getImageSrc };
}

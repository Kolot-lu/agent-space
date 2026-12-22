import fs from "fs/promises";
import { signal } from "nsh";
import {
  addAttachmentBytes,
  addAttachmentFromFile,
  bytesToBase64,
  errorMessage,
  type AttachmentCache,
  type DaemonClient,
} from "../../api";
import type { AttachmentDto, AttachmentId, ProjectId } from "../../generated";
import {
  formatByteSize,
  screenshotAttachmentName,
  type ComposerAttachmentChip,
} from "../../ui";
import { fileNameFromPath } from "../../ui/composer";

type DraftAttachment = {
  readonly localId: string;
  readonly name: string;
  readonly size: number | null;
  readonly kind: "image" | "file";
  readonly previewSrc: string | null;
  readonly status: "uploading" | "ready" | "error";
  readonly error: string | null;
  readonly attachment: AttachmentDto | null;
};

async function readLaptopFile(path: string): Promise<Uint8Array> {
  return await fs.readFile(path);
}

/**
 * Pending composer attachments: upload, chips, ready ids, and clear-after-send.
 */
export function createComposerAttachments(options: {
  readonly client: () => DaemonClient | undefined;
  readonly project: () => ProjectId | undefined;
  readonly cache: () => AttachmentCache | null;
}) {
  const items = signal<readonly DraftAttachment[]>([]);
  let seq = 0;

  function chips(): ComposerAttachmentChip[] {
    return items().map((item) => ({
      id: item.localId,
      name: item.name,
      sizeLabel:
        item.size != null ? formatByteSize(item.size) : "",
      kind: item.kind,
      previewSrc: item.previewSrc,
      uploading: item.status === "uploading",
      error: item.error,
    }));
  }

  function readyIds(): AttachmentId[] {
    return items()
      .filter((item) => item.status === "ready" && item.attachment != null)
      .map((item) => item.attachment!.id);
  }

  function canSend(): boolean {
    const list = items();
    if (list.some((item) => item.status === "uploading")) {
      return false;
    }
    return list.some((item) => item.status === "ready");
  }

  function remove(localId: string): void {
    items.set(items().filter((item) => item.localId !== localId));
  }

  function clear(): void {
    items.set([]);
  }

  function patch(localId: string, next: Partial<DraftAttachment>): void {
    items.set(
      items().map((item) =>
        item.localId === localId ? { ...item, ...next } : item,
      ),
    );
  }

  async function finish(
    localId: string,
    uploaded: Promise<AttachmentDto>,
  ): Promise<void> {
    try {
      const attachment = await uploaded;
      let previewSrc = items().find((item) => item.localId === localId)
        ?.previewSrc ?? null;
      if (attachment.kind === "image" && previewSrc == null) {
        previewSrc = (await options.cache()?.getImageSrc(attachment.id)) ?? null;
      }
      patch(localId, {
        status: "ready",
        attachment,
        name: attachment.name,
        size: attachment.size,
        kind: attachment.kind === "image" ? "image" : "file",
        previewSrc,
        error: null,
      });
    } catch (err) {
      patch(localId, {
        status: "error",
        error: errorMessage(err),
      });
    }
  }

  function begin(
    partial: Omit<DraftAttachment, "localId" | "status" | "error" | "attachment">,
  ): string {
    seq += 1;
    const localId = `att-${seq}`;
    items.set([
      ...items(),
      {
        ...partial,
        localId,
        status: "uploading",
        error: null,
        attachment: null,
      },
    ]);
    return localId;
  }

  function daemon(): { client: DaemonClient; project: ProjectId } | null {
    const client = options.client();
    const project = options.project();
    if (client == null || project == null) {
      return null;
    }
    return { client, project };
  }

  async function addBytes(
    name: string,
    mime: string | undefined,
    bytes: Uint8Array,
    previewSrc: string | null,
  ): Promise<void> {
    const ready = daemon();
    if (ready == null) {
      return;
    }
    const localId = begin({
      name,
      size: bytes.byteLength,
      kind: mime != null && mime.startsWith("image/") ? "image" : "file",
      previewSrc,
    });
    await finish(
      localId,
      addAttachmentBytes(ready.client, ready.project, name, mime, bytes),
    );
  }

  async function addPath(path: string): Promise<void> {
    const ready = daemon();
    if (ready == null) {
      return;
    }
    const name = fileNameFromPath(path);
    const image = /\.(png|jpe?g|gif|webp)$/i.test(name);
    const localId = begin({
      name,
      size: null,
      kind: image ? "image" : "file",
      previewSrc: null,
    });
    await finish(
      localId,
      addAttachmentFromFile(ready.client, ready.project, path, readLaptopFile),
    );
  }

  async function addPaths(paths: readonly string[]): Promise<void> {
    for (const path of paths) {
      await addPath(path);
    }
  }

  async function addScreenshot(bytes: Uint8Array, mime: string): Promise<void> {
    const preview = `data:${mime};base64,${bytesToBase64(bytes)}`;
    await addBytes(screenshotAttachmentName(), mime, bytes, preview);
  }

  return {
    chips,
    readyIds,
    canSend,
    remove,
    clear,
    addBytes,
    addPath,
    addPaths,
    addScreenshot,
  };
}

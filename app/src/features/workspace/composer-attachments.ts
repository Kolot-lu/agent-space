import { signal } from "nsh";
import {
  addAttachmentBytes,
  addAttachmentFromFile,
  bytesToBase64,
  errorMessage,
  type AttachmentCache,
  type DaemonClient,
  type LaptopFiles,
} from "../../api";
import type { AttachmentDto, AttachmentId, ProjectId } from "../../generated";
import {
  formatByteSize,
  screenshotAttachmentName,
  type ComposerAttachmentChip,
} from "../../ui";
import { fileNameFromPath } from "../../ui/composer";
import { laptopFiles } from "./laptop-files";

export type DraftAttachment = {
  readonly localId: string;
  readonly name: string;
  readonly size: number | null;
  readonly kind: "image" | "file";
  readonly previewSrc: string | null;
  readonly status: "uploading" | "ready" | "error";
  readonly error: string | null;
  readonly attachment: AttachmentDto | null;
  /** Whole percent of a chunked upload; `null` before the first progress. */
  readonly progress: number | null;
};

/** The files waiting in one message field, and their uploads. */
export function createAttachmentDraft() {
  return {
    items: signal<readonly DraftAttachment[]>([]),
    uploads: new Map<string, AbortController>(),
    seq: 0,
  };
}

export type AttachmentDraft = ReturnType<typeof createAttachmentDraft>;

/** Whole percent of `done` in `total`, never 100 before the end. */
function wholePercent(done: number, total: number): number {
  return total <= 0 ? 100 : Math.min(100, Math.floor((done / total) * 100));
}

/**
 * Pending composer attachments: upload, chips, ready ids, and taking them for a send.
 */
export function createComposerAttachments(options: {
  readonly client: () => DaemonClient | undefined;
  readonly project: () => ProjectId | undefined;
  readonly cache: () => AttachmentCache | null;
  /** Where the files are kept; a composer that shows several conversations passes theirs. */
  readonly draft?: () => AttachmentDraft;
  /** Laptop file access; tests inject fakes. */
  readonly files?: LaptopFiles;
}) {
  const own = createAttachmentDraft();
  const draft = (): AttachmentDraft => options.draft?.() ?? own;
  const items = (): readonly DraftAttachment[] => draft().items();
  const files = options.files ?? laptopFiles;
  function chips(): ComposerAttachmentChip[] {
    return items().map((item) => ({
      id: item.localId,
      name: item.name,
      sizeLabel:
        item.size != null ? formatByteSize(item.size) : "",
      kind: item.kind,
      previewSrc: item.previewSrc,
      uploading: item.status === "uploading",
      progressPercent: item.progress,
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
    const at = draft();
    at.uploads.get(localId)?.abort();
    at.uploads.delete(localId);
    at.items.set(at.items().filter((item) => item.localId !== localId));
  }

  /**
   * Takes the files out of the field for a send; uploads still running stay. Returns a way to
   * put them back where they came from.
   */
  function take(): () => void {
    const at = draft();
    const taken = at.items().filter((item) => item.status !== "uploading");
    at.items.set(at.items().filter((item) => item.status === "uploading"));
    return () => at.items.set([...taken, ...at.items()]);
  }

  function patch(at: AttachmentDraft, localId: string, next: Partial<DraftAttachment>): void {
    at.items.set(
      at.items().map((item) =>
        item.localId === localId ? { ...item, ...next } : item,
      ),
    );
  }

  async function finish(
    at: AttachmentDraft,
    localId: string,
    uploaded: Promise<AttachmentDto>,
  ): Promise<void> {
    try {
      const attachment = await uploaded;
      at.uploads.delete(localId);
      let previewSrc = at.items().find((item) => item.localId === localId)
        ?.previewSrc ?? null;
      if (attachment.kind === "image" && previewSrc == null) {
        previewSrc = (await options.cache()?.getImageSrc(attachment.id)) ?? null;
      }
      patch(at, localId, {
        status: "ready",
        attachment,
        name: attachment.name,
        size: attachment.size,
        kind: attachment.kind === "image" ? "image" : "file",
        previewSrc,
        error: null,
        progress: null,
      });
    } catch (err) {
      at.uploads.delete(localId);
      patch(at, localId, {
        status: "error",
        error: errorMessage(err),
      });
    }
  }

  function begin(
    at: AttachmentDraft,
    partial: Omit<DraftAttachment, "localId" | "status" | "error" | "attachment" | "progress">,
  ): string {
    at.seq += 1;
    const localId = `att-${at.seq}`;
    at.items.set([
      ...at.items(),
      {
        ...partial,
        localId,
        status: "uploading",
        error: null,
        attachment: null,
        progress: null,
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
    const at = draft();
    const localId = begin(at, {
      name,
      size: bytes.byteLength,
      kind: mime != null && mime.startsWith("image/") ? "image" : "file",
      previewSrc,
    });
    await finish(
      at,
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
    const at = draft();
    const localId = begin(at, {
      name,
      size: null,
      kind: image ? "image" : "file",
      previewSrc: null,
    });
    const controller = new AbortController();
    at.uploads.set(localId, controller);
    await finish(
      at,
      localId,
      addAttachmentFromFile(ready.client, ready.project, path, files, {
        signal: controller.signal,
        onProgress: (done, total) => patch(at, localId, { progress: wholePercent(done, total) }),
      }),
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
    take,
    addBytes,
    addPath,
    addPaths,
    addScreenshot,
  };
}

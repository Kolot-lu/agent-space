import type { AttachmentDto, AttachmentId, ProjectId } from "../generated";
import { bytesToBase64 } from "./bytes-base64";
import type { DaemonClient } from "./client";
import { isRemoteClient } from "./device-client";
import { expectOutput } from "./expect-output";
import { uploadChunked, type ChunkSource, type UploadOptions } from "./transfer";

/**
 * Uploads attachment bytes (`add_attachment`), used for pasted screenshots.
 */
export async function addAttachmentBytes(
  client: DaemonClient,
  project: ProjectId,
  name: string,
  mime: string | undefined,
  bytes: Uint8Array,
): Promise<AttachmentDto> {
  const outcome = await client.request({
    type: "add_attachment",
    project,
    name,
    ...(mime != null && mime !== "" ? { mime } : {}),
    data_base64: bytesToBase64(bytes),
  });
  return expectOutput(outcome, "attachment", "add_attachment").attachment;
}

/**
 * Copies a local file into the project attachment store (`add_attachment_from_path`).
 */
export async function addAttachmentFromPath(
  client: DaemonClient,
  project: ProjectId,
  path: string,
): Promise<AttachmentDto> {
  const outcome = await client.request({
    type: "add_attachment_from_path",
    project,
    path,
  });
  return expectOutput(outcome, "attachment", "add_attachment_from_path")
    .attachment;
}

/**
 * Loads attachment metadata for the given ids (`get_attachments`).
 * Unknown ids are skipped by the daemon.
 */
export async function getAttachments(
  client: DaemonClient,
  ids: readonly AttachmentId[],
): Promise<AttachmentDto[]> {
  const outcome = await client.request({
    type: "get_attachments",
    ids: [...ids],
  });
  return expectOutput(outcome, "attachments", "get_attachments").attachments;
}

/**
 * Loads image bytes for a thumbnail or lightbox (`get_attachment_content`).
 */
export async function getAttachmentContent(
  client: DaemonClient,
  id: AttachmentId,
): Promise<{ readonly mime: string; readonly data_base64: string }> {
  const outcome = await client.request({
    type: "get_attachment_content",
    id,
  });
  const output = expectOutput(
    outcome,
    "attachment_content",
    "get_attachment_content",
  );
  return { mime: output.mime, data_base64: output.data_base64 };
}

/** Files over this many bytes go in chunks even on this device (the daemon's one-shot limit). */
export const CHUNKED_THRESHOLD_BYTES = 20 * 1024 * 1024;

/** A laptop file opened for chunked reading; `close` frees the handle. */
export type LaptopFile = {
  readonly source: ChunkSource;
  close(): Promise<void>;
};

/** Laptop file access, injected so the API layer stays free of native modules. */
export type LaptopFiles = {
  /** Size in bytes. */
  size(path: string): Promise<number>;
  /** Opens the file and hashes it for {@link ChunkSource.sha256}. */
  open(path: string): Promise<LaptopFile>;
};

/** Size of the file, or 0 when it cannot be read: the daemon then reports the real problem. */
async function sizeOrZero(files: LaptopFiles, path: string): Promise<number> {
  try {
    return await files.size(path);
  } catch {
    return 0;
  }
}

/**
 * Adds a file the user picked on this laptop. Remote devices, and any file over
 * 20 MiB, go through the chunked upload (the laptop path is never sent); smaller
 * files on this device are copied from the path.
 */
export async function addAttachmentFromFile(
  client: DaemonClient,
  project: ProjectId,
  path: string,
  files: LaptopFiles,
  opts: UploadOptions = {},
): Promise<AttachmentDto> {
  const remote = isRemoteClient(client);
  if (!remote && (await sizeOrZero(files, path)) <= CHUNKED_THRESHOLD_BYTES) {
    return addAttachmentFromPath(client, project, path);
  }
  const name = path.split(/[/\\]/).pop() ?? path;
  const file = await files.open(path);
  try {
    return await uploadChunked(client, project, name, undefined, file.source, opts);
  } finally {
    await file.close().catch(() => undefined);
  }
}

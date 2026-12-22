import type { AttachmentDto, AttachmentId, ProjectId } from "../generated";
import { bytesToBase64 } from "./bytes-base64";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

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

/**
 * Uploads a file the user picked on this laptop. Remote devices only get bytes
 * (`add_attachment`): the laptop path means nothing there and is never sent.
 */
export async function addAttachmentFromFile(
  client: DaemonClient,
  project: ProjectId,
  path: string,
  readBytes: (path: string) => Promise<Uint8Array>,
): Promise<AttachmentDto> {
  if (client.device == null) {
    return addAttachmentFromPath(client, project, path);
  }
  const name = path.split(/[/\\]/).pop() ?? path;
  return addAttachmentBytes(client, project, name, undefined, await readBytes(path));
}

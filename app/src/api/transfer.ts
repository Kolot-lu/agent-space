import type { AttachmentDto, ProjectId, UploadDto } from "../generated";
import { bytesToBase64 } from "./bytes-base64";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";
import {
  DEFAULT_RETRY,
  abortError,
  hasCode,
  isTransportError,
  sleep,
  throwIfAborted,
  withTransportRetry,
  type RetryPolicy,
} from "./transfer-retry";

export { downloadChunked, type DownloadOptions, type DownloadSink } from "./transfer-download";
export { isAbortError, type RetryPolicy } from "./transfer-retry";

/** A file the upload reads from; all I/O is injected so tests need no disk. */
export type ChunkSource = {
  readonly size: number;
  /** Lowercase hex SHA-256 of the whole file. */
  readonly sha256: string;
  read(offset: number, len: number): Promise<Uint8Array>;
};

/** Options of {@link uploadChunked}. */
export type UploadOptions = {
  onProgress?(received: number, size: number): void;
  /** Aborting sends `cancel_upload` and rejects with an `AbortError`. */
  signal?: AbortSignal;
  retry?: RetryPolicy;
};

type Requester = Pick<DaemonClient, "request">;

async function beginUpload(
  client: Requester,
  project: ProjectId,
  name: string,
  mime: string | undefined,
  source: ChunkSource,
): Promise<UploadDto> {
  const outcome = await client.request({
    type: "begin_upload",
    project,
    name,
    ...(mime != null && mime !== "" ? { mime } : {}),
    size: source.size,
    sha256: source.sha256,
  });
  return expectOutput(outcome, "upload", "begin_upload").upload;
}

/**
 * Uploads a file in chunks (`begin_upload` → `upload_chunk`… → `finish_upload`).
 * Continues from the daemon's `received` after a wrong offset or a dropped
 * connection, returns at once when the daemon already holds the same bytes,
 * and cancels the upload when aborted.
 */
export async function uploadChunked(
  client: Requester,
  project: ProjectId,
  name: string,
  mime: string | undefined,
  source: ChunkSource,
  opts: UploadOptions = {},
): Promise<AttachmentDto> {
  const retry = opts.retry ?? DEFAULT_RETRY;
  let uploadId: string | null = null;
  let cancelled = false;
  // Cancel at once on abort, not when the loop next looks (a read or request may be stuck).
  const cancel = async (): Promise<void> => {
    if (cancelled || uploadId == null) {
      return;
    }
    cancelled = true;
    await client.request({ type: "cancel_upload", upload: uploadId }).catch(() => undefined);
  };
  const onAbort = (): void => void cancel();
  opts.signal?.addEventListener("abort", onAbort);
  const begin = async (): Promise<UploadDto> => {
    const state = await withTransportRetry(
      () => beginUpload(client, project, name, mime, source),
      retry,
      opts.signal,
    );
    uploadId = state.upload;
    return state;
  };
  try {
    let state = await begin();
    if (state.attachment != null) {
      opts.onProgress?.(source.size, source.size);
      return state.attachment;
    }
    let received = state.received;
    let failures = 0;
    opts.onProgress?.(received, source.size);
    while (received < source.size) {
      throwIfAborted(opts.signal);
      const len = Math.min(state.chunk_bytes, source.size - received);
      const data = bytesToBase64(await source.read(received, len));
      throwIfAborted(opts.signal);
      try {
        const outcome = await client.request({
          type: "upload_chunk",
          upload: state.upload,
          offset: received,
          data,
        });
        state = expectOutput(outcome, "upload", "upload_chunk").upload;
      } catch (err) {
        if (!hasCode(err, "already_exists") && !isTransportError(err)) {
          throw err;
        }
        if (isTransportError(err)) {
          failures += 1;
          if (failures > retry.attempts) {
            throw err;
          }
          await sleep(retry.delayMs);
        }
        state = await begin();
        if (state.attachment != null) {
          opts.onProgress?.(source.size, source.size);
          return state.attachment;
        }
      }
      if (state.received > received) {
        failures = 0;
      }
      received = state.received;
      opts.onProgress?.(received, source.size);
    }
    throwIfAborted(opts.signal);
    const done = await client.request({ type: "finish_upload", upload: state.upload });
    return expectOutput(done, "attachment", "finish_upload").attachment;
  } catch (err) {
    if (opts.signal?.aborted === true) {
      await cancel();
      throw abortError();
    }
    throw err;
  } finally {
    opts.signal?.removeEventListener("abort", onAbort);
  }
}

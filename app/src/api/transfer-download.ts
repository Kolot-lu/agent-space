import type { DownloadDto, DownloadSource } from "../generated";
import { base64ToBytes } from "./bytes-base64";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";
import {
  DEFAULT_RETRY,
  hasCode,
  throwIfAborted,
  withTransportRetry,
  type RetryPolicy,
} from "./transfer-retry";

/** Where downloaded bytes go; chunks arrive in order at their offsets. */
export type DownloadSink = {
  write(offset: number, bytes: Uint8Array): Promise<void>;
};

/** Options of {@link downloadChunked}. */
export type DownloadOptions = {
  onProgress?(done: number, size: number): void;
  signal?: AbortSignal;
  retry?: RetryPolicy;
  /** Hash of what the sink holds now; compared with the daemon's sha256. */
  sha256?(): Promise<string>;
};

type Requester = Pick<DaemonClient, "request">;

async function beginDownload(
  client: Requester,
  source: DownloadSource,
  opts: DownloadOptions,
): Promise<DownloadDto> {
  return withTransportRetry(
    async () => {
      const outcome = await client.request({ type: "begin_download", source });
      return expectOutput(outcome, "download", "begin_download").download;
    },
    opts.retry ?? DEFAULT_RETRY,
    opts.signal,
  );
}

/**
 * Downloads a daemon file chunk by chunk into `sink`, checks its sha256 and
 * always sends `finish_download`. A daemon that forgot the download (restart)
 * is asked once more and the file restarts from byte 0.
 */
export async function downloadChunked(
  client: Requester,
  source: DownloadSource,
  sink: DownloadSink,
  opts: DownloadOptions = {},
): Promise<DownloadDto> {
  const retry = opts.retry ?? DEFAULT_RETRY;
  let info = await beginDownload(client, source, opts);
  try {
    let restarted = false;
    let offset = 0;
    for (;;) {
      throwIfAborted(opts.signal);
      let chunk: { data: string; eof: boolean };
      try {
        const current = info.download;
        chunk = await withTransportRetry(
          async () => {
            const outcome = await client.request({
              type: "download_chunk",
              download: current,
              offset,
            });
            return expectOutput(outcome, "download_chunk", "download_chunk");
          },
          retry,
          opts.signal,
        );
      } catch (err) {
        if (!restarted && hasCode(err, "not_found")) {
          restarted = true;
          info = await beginDownload(client, source, opts);
          offset = 0;
          continue;
        }
        throw err;
      }
      const bytes = base64ToBytes(chunk.data);
      if (bytes.length === 0 && !chunk.eof) {
        throw new Error("Download stalled: the device sent an empty chunk");
      }
      await sink.write(offset, bytes);
      offset += bytes.length;
      opts.onProgress?.(offset, info.size);
      if (chunk.eof) {
        break;
      }
    }
    if (opts.sha256 != null && (await opts.sha256()) !== info.sha256) {
      throw new Error("Download is corrupt (hash mismatch)");
    }
    return info;
  } finally {
    await client
      .request({ type: "finish_download", download: info.download })
      .catch(() => undefined);
  }
}

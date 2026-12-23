import { expect, test } from "nsh/test";
import type { AttachmentDto, Command, CommandOutput, Outcome } from "../generated";
import { base64ToBytes, bytesToBase64 } from "./bytes-base64";
import { DaemonError } from "./errors";
import { downloadChunked, isAbortError, uploadChunked, type ChunkSource } from "./transfer";

const ATT: AttachmentDto = {
  id: "att-1",
  name: "big.bin",
  mime: "application/octet-stream",
  kind: "other",
  size: 10,
  created_at: 1,
};
const FAST = { attempts: 3, delayMs: 1 };
const CHUNK = 4;

function bytesOf(size: number): Uint8Array {
  return Uint8Array.from({ length: size }, (_, i) => (i * 7 + 3) & 255);
}

function source(data: Uint8Array): ChunkSource {
  return {
    size: data.length,
    sha256: "f".repeat(64),
    read: async (offset, len) => data.slice(offset, offset + len),
  };
}

function failure(code: string, message = code): Error {
  return DaemonError.fromApiError({ code: code as never, message });
}

function transportError(): Error {
  return new DaemonError("disconnected", "socket closed");
}

type Handler = (command: Command) => CommandOutput | Error;

/** A client whose `request` is scripted by `handler`; records every command. */
function scripted(handler: Handler) {
  const sent: Command[] = [];
  return {
    sent,
    client: {
      request: async (command: Command): Promise<Outcome> => {
        sent.push(command);
        const answer = handler(command);
        if (answer instanceof DaemonError && answer.code != null) {
          return { status: "failure", error: { code: answer.code, message: answer.message } };
        }
        if (answer instanceof Error) {
          throw answer;
        }
        return { status: "success", output: answer };
      },
    },
  };
}

/** A daemon that keeps uploaded bytes; `hooks.before` may inject faults per chunk. */
function uploadDaemon(size: number, hooks: { before?: (offset: number, nth: number) => Error | null } = {}) {
  const store = new Uint8Array(size);
  let received = 0;
  let chunks = 0;
  const upload = (extra: Partial<{ attachment: AttachmentDto }> = {}): CommandOutput => ({
    type: "upload",
    upload: { upload: "up-1", received, chunk_bytes: CHUNK, ...extra },
  });
  const daemon = scripted((command) => {
    switch (command.type) {
      case "begin_upload":
        return upload();
      case "upload_chunk": {
        chunks += 1;
        const fault = hooks.before?.(command.offset, chunks);
        if (fault != null) {
          return fault;
        }
        if (command.offset !== received) {
          return failure("already_exists", `expected offset ${received}`);
        }
        const raw = base64ToBytes(command.data);
        store.set(raw, received);
        received += raw.length;
        return upload();
      }
      case "finish_upload":
        return { type: "attachment", attachment: ATT };
      default:
        return { type: "done" };
    }
  });
  return { ...daemon, store, jump: (to: number) => (received = to) };
}

const types = (sent: readonly Command[]) => sent.map((c) => c.type);

test("fresh upload goes in chunks with progress", async () => {
  const data = bytesOf(10);
  const daemon = uploadDaemon(10);
  const progress: number[] = [];
  const att = await uploadChunked(daemon.client, "p1", "big.bin", undefined, source(data), {
    onProgress: (received) => progress.push(received),
    retry: FAST,
  });
  expect(att.id).toBe("att-1");
  expect(types(daemon.sent)).toEqual([
    "begin_upload",
    "upload_chunk",
    "upload_chunk",
    "upload_chunk",
    "finish_upload",
  ]);
  expect(progress).toEqual([0, 4, 8, 10]);
  expect(Array.from(daemon.store)).toEqual(Array.from(data));
});

test("an attachment the daemon already holds is returned without chunks", async () => {
  const daemon = scripted(() => ({
    type: "upload",
    upload: { upload: "up-1", received: 0, chunk_bytes: CHUNK, attachment: ATT },
  }));
  const progress: number[] = [];
  const att = await uploadChunked(daemon.client, "p1", "big.bin", undefined, source(bytesOf(10)), {
    onProgress: (received) => progress.push(received),
  });
  expect(att).toEqual(ATT);
  expect(types(daemon.sent)).toEqual(["begin_upload"]);
  expect(progress[progress.length - 1]).toBe(10);
});

test("a wrong offset re-reads received and continues from there", async () => {
  const data = bytesOf(10);
  const daemon = uploadDaemon(10);
  let jumped = false;
  const wrapped = {
    request: async (command: Command) => {
      if (command.type === "upload_chunk" && command.offset === 4 && !jumped) {
        jumped = true;
        // another client already pushed the first 8 bytes
        daemon.store.set(data.slice(4, 8), 4);
        daemon.jump(8);
      }
      return daemon.client.request(command);
    },
  };
  await uploadChunked(wrapped, "p1", "big.bin", undefined, source(data), { retry: FAST });
  const offsets = daemon.sent.flatMap((c) => (c.type === "upload_chunk" ? [c.offset] : []));
  expect(offsets).toEqual([0, 4, 8]);
  expect(types(daemon.sent).filter((t) => t === "begin_upload").length).toBe(2);
  expect(Array.from(daemon.store)).toEqual(Array.from(data));
});

test("a dropped connection mid-file resumes and ends with the same bytes", async () => {
  const data = bytesOf(10);
  const daemon = uploadDaemon(10, { before: (_o, nth) => (nth === 2 ? transportError() : null) });
  await uploadChunked(daemon.client, "p1", "big.bin", undefined, source(data), { retry: FAST });
  expect(Array.from(daemon.store)).toEqual(Array.from(data));
  expect(types(daemon.sent).filter((t) => t === "finish_upload").length).toBe(1);
});

test("gives up after the allowed attempts with the last error", async () => {
  const daemon = scripted(() => transportError());
  let message = "";
  try {
    await uploadChunked(daemon.client, "p1", "big.bin", undefined, source(bytesOf(10)), {
      retry: { attempts: 2, delayMs: 1 },
    });
  } catch (err) {
    message = (err as Error).message;
  }
  expect(message).toBe("socket closed");
  expect(daemon.sent.length).toBe(3);
});

test("aborting cancels the upload and rejects with an AbortError", async () => {
  const data = bytesOf(10);
  const controller = new AbortController();
  const daemon = uploadDaemon(10, {
    before: (_offset, nth) => {
      if (nth === 1) controller.abort();
      return null;
    },
  });
  let aborted = false;
  try {
    await uploadChunked(daemon.client, "p1", "big.bin", undefined, source(data), {
      signal: controller.signal,
      retry: FAST,
    });
  } catch (err) {
    aborted = isAbortError(err);
  }
  expect(aborted).toBe(true);
  const last = daemon.sent[daemon.sent.length - 1]!;
  expect(last).toEqual({ type: "cancel_upload", upload: "up-1" });
  expect(types(daemon.sent)).not.toContain("finish_upload");
});

/** A daemon serving `data` in `CHUNK`-byte pieces. */
function downloadDaemon(data: Uint8Array, hooks: { before?: (nth: number) => Error | null } = {}) {
  let nth = 0;
  return scripted((command) => {
    switch (command.type) {
      case "begin_download":
        return {
          type: "download",
          download: { download: `dl-${nth}`, name: "big.bin", size: data.length, sha256: "a".repeat(64) },
        };
      case "download_chunk": {
        nth += 1;
        const fault = hooks.before?.(nth);
        if (fault != null) {
          return fault;
        }
        const end = Math.min(command.offset + CHUNK, data.length);
        return {
          type: "download_chunk",
          data: bytesToBase64(data.slice(command.offset, end)),
          eof: end >= data.length,
        };
      }
      default:
        return { type: "done" };
    }
  });
}

function memorySink(size: number) {
  const bytes = new Uint8Array(size);
  const writes: number[] = [];
  return {
    bytes,
    writes,
    sink: {
      write: async (offset: number, chunk: Uint8Array) => {
        writes.push(offset);
        bytes.set(chunk, offset);
      },
    },
  };
}

test("a download writes each chunk at its offset and checks the hash", async () => {
  const data = bytesOf(10);
  const daemon = downloadDaemon(data);
  const out = memorySink(10);
  const progress: number[] = [];
  const info = await downloadChunked(daemon.client, { type: "attachment", id: "att-1" }, out.sink, {
    onProgress: (done) => progress.push(done),
    sha256: async () => "a".repeat(64),
    retry: FAST,
  });
  expect(info.size).toBe(10);
  expect(out.writes).toEqual([0, 4, 8]);
  expect(progress).toEqual([4, 8, 10]);
  expect(Array.from(out.bytes)).toEqual(Array.from(data));
  expect(types(daemon.sent)[types(daemon.sent).length - 1]).toBe("finish_download");
});

test("a hash mismatch rejects and still finishes the download", async () => {
  const daemon = downloadDaemon(bytesOf(10));
  const out = memorySink(10);
  let message = "";
  try {
    await downloadChunked(daemon.client, { type: "attachment", id: "att-1" }, out.sink, {
      sha256: async () => "b".repeat(64),
      retry: FAST,
    });
  } catch (err) {
    message = (err as Error).message;
  }
  expect(message).toBe("Download is corrupt (hash mismatch)");
  expect(types(daemon.sent)[types(daemon.sent).length - 1]).toBe("finish_download");
});

test("not_found mid download restarts from byte 0 once", async () => {
  const data = bytesOf(10);
  const daemon = downloadDaemon(data, { before: (nth) => (nth === 2 ? failure("not_found") : null) });
  const out = memorySink(10);
  await downloadChunked(daemon.client, { type: "attachment", id: "att-1" }, out.sink, {
    sha256: async () => "a".repeat(64),
    retry: FAST,
  });
  expect(out.writes).toEqual([0, 0, 4, 8]);
  expect(types(daemon.sent).filter((t) => t === "begin_download").length).toBe(2);
  expect(Array.from(out.bytes)).toEqual(Array.from(data));
});

test("base64ToBytes inverts bytesToBase64 for every length", () => {
  for (let size = 0; size < 9; size += 1) {
    const data = bytesOf(size);
    expect(Array.from(base64ToBytes(bytesToBase64(data)))).toEqual(Array.from(data));
  }
});

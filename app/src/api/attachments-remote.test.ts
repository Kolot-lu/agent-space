import { expect, test } from "nsh/test";
import { createFakeDevice } from "../shell/devices/fake-device";
import { addAttachmentFromFile } from "./attachments";
import { wait } from "./fake-client";

const ATT = { id: "att-1", name: "notes.txt", mime: "text/plain", kind: "other" as const, size: 3, created_at: 1 };

async function started(device?: string) {
  const fake = createFakeDevice({ device, answer: () => ({ type: "attachment", attachment: ATT }) });
  fake.client.start();
  await wait(20);
  fake.welcome();
  await wait(20);
  return fake;
}

const NO_FILES = {
  size: async () => 3,
  open: async () => {
    throw new Error("must not open");
  },
};

test("a remote device uploads in chunks; the laptop path is never sent", async () => {
  const fake = createFakeDevice({
    device: "dev-vps",
    answer: (command) =>
      command.type === "begin_upload"
        ? { type: "upload", upload: { upload: "up-1", received: 0, chunk_bytes: 1024, attachment: ATT } }
        : { type: "done" },
  });
  fake.client.start();
  await wait(20);
  fake.welcome();
  await wait(20);
  let closed = false;
  await addAttachmentFromFile(fake.client, "p1", "/Users/me/notes.txt", {
    size: async () => 3,
    open: async () => ({
      source: { size: 3, sha256: "a".repeat(64), read: async () => new Uint8Array([1, 2, 3]) },
      close: async () => {
        closed = true;
      },
    }),
  });
  const sent = fake.sent();
  expect(sent.map((c) => c.type)).toEqual(["begin_upload"]);
  expect(JSON.stringify(sent)).not.toContain("/Users/me");
  expect(sent[0]).toMatchObject({ name: "notes.txt", size: 3 });
  expect(closed).toBe(true);
  fake.client.dispose();
});

test("this device keeps copying small files from the path", async () => {
  const fake = await started();
  await addAttachmentFromFile(fake.client, "p1", "/Users/me/notes.txt", NO_FILES);
  expect(fake.sent().map((c) => c.type)).toEqual(["add_attachment_from_path"]);
  fake.client.dispose();
});

test("this device sends a file over 20 MiB in chunks", async () => {
  const fake = createFakeDevice({
    answer: (command) =>
      command.type === "begin_upload"
        ? { type: "upload", upload: { upload: "up-1", received: 0, chunk_bytes: 1024, attachment: ATT } }
        : { type: "done" },
  });
  fake.client.start();
  await wait(20);
  fake.welcome();
  await wait(20);
  await addAttachmentFromFile(fake.client, "p1", "/Users/me/big.bin", {
    size: async () => 30 * 1024 * 1024,
    open: async () => ({
      source: { size: 30 * 1024 * 1024, sha256: "a".repeat(64), read: async () => new Uint8Array() },
      close: async () => undefined,
    }),
  });
  expect(fake.sent().map((c) => c.type)).toEqual(["begin_upload"]);
  fake.client.dispose();
});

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

test("a remote device only gets bytes; the laptop path is never sent", async () => {
  const fake = await started("dev-vps");
  let read = "";
  await addAttachmentFromFile(fake.client, "p1", "/Users/me/notes.txt", async (path) => {
    read = path;
    return new Uint8Array([1, 2, 3]);
  });
  expect(read).toBe("/Users/me/notes.txt");
  const sent = fake.sent();
  expect(sent.map((c) => c.type)).toEqual(["add_attachment"]);
  expect(JSON.stringify(sent)).not.toContain("/Users/me");
  expect(sent[0]).toMatchObject({ name: "notes.txt", data_base64: "AQID" });
  fake.client.dispose();
});

test("this device keeps copying from the path", async () => {
  const fake = await started();
  await addAttachmentFromFile(fake.client, "p1", "/Users/me/notes.txt", async () => {
    throw new Error("must not read");
  });
  expect(fake.sent().map((c) => c.type)).toEqual(["add_attachment_from_path"]);
  fake.client.dispose();
});

import { expect, test } from "nsh/test";
import { SAMPLE_AGENTS } from "../features/workspace/sample-agents";
import {
  addAttachmentBytes,
  addAttachmentFromPath,
  getAttachmentContent,
  getAttachments,
} from "./attachments";
import { sendInput } from "./agents";
import { bytesToBase64 } from "./bytes-base64";
import { exchange, openedClient } from "./fake-client";

const PROJECT = SAMPLE_AGENTS[0]!.project_id;
const AGENT = SAMPLE_AGENTS[0]!.id;
const ATT = {
  id: "att-1",
  name: "checkout-422.png",
  mime: "image/png",
  kind: "image" as const,
  size: 240_000,
  created_at: 1,
};

test("addAttachmentBytes sends add_attachment with base64 bytes", async () => {
  const { client, socket } = await openedClient();
  const bytes = new Uint8Array([1, 2, 3]);
  const pending = addAttachmentBytes(
    client,
    PROJECT,
    "Screenshot 14-08-01.png",
    "image/png",
    bytes,
  );
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "attachment", attachment: ATT },
  });
  expect(command).toEqual({
    type: "add_attachment",
    project: PROJECT,
    name: "Screenshot 14-08-01.png",
    mime: "image/png",
    data_base64: bytesToBase64(bytes),
  });
  await expect(pending).resolves.toEqual(ATT);
  client.dispose();
});

test("addAttachmentFromPath sends add_attachment_from_path", async () => {
  const { client, socket } = await openedClient();
  const pending = addAttachmentFromPath(
    client,
    PROJECT,
    "/Users/me/shots/error.log",
  );
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "attachment", attachment: { ...ATT, name: "error.log", kind: "text", mime: "text/plain" } },
  });
  expect(command).toEqual({
    type: "add_attachment_from_path",
    project: PROJECT,
    path: "/Users/me/shots/error.log",
  });
  client.dispose();
});

test("getAttachments and getAttachmentContent hit the matching commands", async () => {
  const { client, socket } = await openedClient();
  const pendingMeta = getAttachments(client, [ATT.id]);
  const metaCmd = await exchange(socket, pendingMeta, {
    status: "success",
    output: { type: "attachments", attachments: [ATT] },
  });
  expect(metaCmd).toEqual({ type: "get_attachments", ids: [ATT.id] });

  const pendingBytes = getAttachmentContent(client, ATT.id);
  const contentCmd = await exchange(socket, pendingBytes, {
    status: "success",
    output: {
      type: "attachment_content",
      mime: "image/png",
      data_base64: "abc",
    },
  });
  expect(contentCmd).toEqual({ type: "get_attachment_content", id: ATT.id });
  await expect(pendingBytes).resolves.toEqual({
    mime: "image/png",
    data_base64: "abc",
  });
  client.dispose();
});

test("sendInput includes attachment ids", async () => {
  const { client, socket } = await openedClient();
  const pending = sendInput(client, AGENT, "", [ATT.id]);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "prompt_delivery", delivery: { type: "sent" } },
  });
  expect(command).toEqual({
    type: "send_input",
    agent: AGENT,
    text: "",
    attachments: [ATT.id],
  });
  client.dispose();
});

import { expect, test } from "nsh/test";
import type { AttachmentDto, PreviewServerDto } from "../generated";
import { expectDaemonFailure, exchange, openedClient } from "./fake-client";
import {
  capturePreviewScreenshot,
  getPreviewSettings,
  listPreviewScreenshots,
  listPreviewServers,
  onPreviewServersChanged,
  setPreviewSettings,
  watchPreview,
} from "./preview";

const AGENT = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

const SERVER: PreviewServerDto = {
  agent: AGENT,
  port: 5173,
  bind: "loopback",
  kind: "frontend",
  label: "frontend dev server",
  command: "pnpm dev",
  pid: 100,
  state: "up",
  shared: false,
  since: 1,
  last_seen: 2,
};

const SHOT: AttachmentDto = {
  id: "att-1",
  name: "preview-5173-20261223-111500.png",
  mime: "image/png",
  kind: "image",
  size: 10,
  created_at: 3,
};

test("listPreviewServers sends the agent and returns the servers", async () => {
  const { client, socket } = await openedClient();
  const pending = listPreviewServers(client, AGENT);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "preview_servers", servers: [SERVER] },
  });
  expect(command).toEqual({ type: "list_preview_servers", agent: AGENT });
  await expect(pending).resolves.toEqual([SERVER]);
  client.dispose();
});

test("watchPreview sends on and off", async () => {
  const { client, socket } = await openedClient();
  for (const on of [true, false]) {
    const pending = watchPreview(client, AGENT, on);
    const command = await exchange(socket, pending, {
      status: "success",
      output: { type: "done" },
    });
    expect(command).toEqual({ type: "watch_preview", agent: AGENT, on });
  }
  client.dispose();
});

test("capturePreviewScreenshot sends only the options it was given", async () => {
  const { client, socket } = await openedClient();
  const plain = capturePreviewScreenshot(client, AGENT, 5173);
  const first = await exchange(socket, plain, {
    status: "success",
    output: { type: "attachment", attachment: SHOT },
  });
  expect(first).toEqual({ type: "capture_preview_screenshot", agent: AGENT, port: 5173 });
  await expect(plain).resolves.toEqual(SHOT);

  const full = capturePreviewScreenshot(client, AGENT, 8080, {
    path: "/cart",
    width: 800,
    height: 600,
    waitMs: 100,
  });
  const second = await exchange(socket, full, {
    status: "success",
    output: { type: "attachment", attachment: SHOT },
  });
  expect(second).toEqual({
    type: "capture_preview_screenshot",
    agent: AGENT,
    port: 8080,
    path: "/cart",
    width: 800,
    height: 600,
    wait_ms: 100,
  });
  client.dispose();
});

test("capturePreviewScreenshot surfaces the daemon message as is", async () => {
  const { client, socket } = await openedClient();
  await expectDaemonFailure(
    socket,
    capturePreviewScreenshot(client, AGENT, 5173),
    "No Chrome, Chromium or Edge found on laptop. Install one or set Preview → Browser path.",
    "bad_request",
  );
  client.dispose();
});

test("listPreviewScreenshots sends the limit and returns the attachments", async () => {
  const { client, socket } = await openedClient();
  const pending = listPreviewScreenshots(client, AGENT, 10);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "attachments", attachments: [SHOT] },
  });
  expect(command).toEqual({ type: "list_preview_screenshots", agent: AGENT, limit: 10 });
  await expect(pending).resolves.toEqual([SHOT]);
  client.dispose();
});

test("getPreviewSettings maps a missing path to null", async () => {
  const { client, socket } = await openedClient();
  const pending = getPreviewSettings(client);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "preview_settings" },
  });
  expect(command).toEqual({ type: "get_preview_settings" });
  expect(await pending).toBeNull();

  const set = getPreviewSettings(client);
  await exchange(socket, set, {
    status: "success",
    output: { type: "preview_settings", browser_path: "/usr/bin/chromium" },
  });
  await expect(set).resolves.toBe("/usr/bin/chromium");
  client.dispose();
});

test("setPreviewSettings trims the path and clears with an empty one", async () => {
  const { client, socket } = await openedClient();
  const save = setPreviewSettings(client, "  /usr/bin/chromium ");
  const saved = await exchange(socket, save, {
    status: "success",
    output: { type: "preview_settings", browser_path: "/usr/bin/chromium" },
  });
  expect(saved).toEqual({ type: "set_preview_settings", browser_path: "/usr/bin/chromium" });

  const clear = setPreviewSettings(client, "   ");
  const cleared = await exchange(socket, clear, {
    status: "success",
    output: { type: "preview_settings" },
  });
  expect(cleared).toEqual({ type: "set_preview_settings" });
  client.dispose();
});

test("onPreviewServersChanged delivers only preview events", async () => {
  const { client } = await openedClient();
  const seen: string[] = [];
  const off = onPreviewServersChanged(client, (agent, servers) => {
    seen.push(`${agent}:${servers.length}`);
  });
  client.inject({ type: "overlaps_changed", project_id: "p" });
  client.inject({ type: "preview_servers_changed", agent: AGENT, servers: [SERVER] });
  off();
  client.inject({ type: "preview_servers_changed", agent: AGENT, servers: [] });
  expect(seen).toEqual([`${AGENT}:1`]);
  client.dispose();
});

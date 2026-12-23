import { expect, test } from "nsh/test";
import { createFakeDevice } from "../../shell/devices/fake-device";
import type { Command, CommandOutput } from "../../generated";
import { OTHER_AGENT, PREVIEW_AGENT, THREE_SERVERS, THREE_SHOTS, server, shot } from "./fixtures";
import { createPreviewStore } from "./store";

const tick = (): Promise<void> => new Promise((resolve) => setTimeout(resolve, 20));

async function connect(device: ReturnType<typeof createFakeDevice>): Promise<void> {
  device.client.start();
  await tick();
  device.welcome();
  await tick();
}

async function setup(over: (command: Command) => CommandOutput | null = () => null) {
  const device = createFakeDevice({
    answer: (command) => {
      const custom = over(command);
      if (custom != null) {
        return custom;
      }
      switch (command.type) {
        case "list_preview_servers":
          return { type: "preview_servers", servers: [...THREE_SERVERS] };
        case "list_preview_screenshots":
          return { type: "attachments", attachments: [...THREE_SHOTS] };
        default:
          return { type: "done" };
      }
    },
  });
  await connect(device);
  const store = createPreviewStore(device.client);
  const watches = () =>
    device
      .sent()
      .filter((c) => c.type === "watch_preview")
      .map((c) => (c.type === "watch_preview" ? `${c.agent}:${c.on}` : ""));
  return { device, store, watches };
}

test("show lists servers and screenshots, then watches", async () => {
  const { store, watches } = await setup();
  await store.show(PREVIEW_AGENT);
  expect(store.servers().length).toBe(3);
  expect(store.shots().length).toBe(3);
  expect(watches()).toEqual([`${PREVIEW_AGENT}:true`]);
});

test("events update only the matching agent", async () => {
  const { device, store } = await setup();
  await store.show(PREVIEW_AGENT);
  device.client.inject({
    type: "preview_servers_changed",
    agent: OTHER_AGENT,
    servers: [server({ agent: OTHER_AGENT, port: 3000 })],
  });
  expect(store.servers().length).toBe(3);
  device.client.inject({
    type: "preview_servers_changed",
    agent: PREVIEW_AGENT,
    servers: [server({ port: 4000 })],
  });
  expect(store.servers().map((s) => s.port)).toEqual([4000]);
});

test("hide stops the watch and the events", async () => {
  const { device, store, watches } = await setup();
  await store.show(PREVIEW_AGENT);
  store.hide();
  await tick();
  expect(watches()).toEqual([`${PREVIEW_AGENT}:true`, `${PREVIEW_AGENT}:false`]);
  device.client.inject({ type: "preview_servers_changed", agent: PREVIEW_AGENT, servers: [] });
  expect(store.servers().length).toBe(3);
});

test("switching agent unwatches the old one and watches the new one", async () => {
  const { store, watches } = await setup();
  await store.show(PREVIEW_AGENT);
  await store.show(OTHER_AGENT);
  await tick();
  expect(watches()).toEqual([
    `${PREVIEW_AGENT}:true`,
    `${PREVIEW_AGENT}:false`,
    `${OTHER_AGENT}:true`,
  ]);
});

test("capture puts the new shot first and reloads the gallery", async () => {
  const fresh = shot("new", 5173, 0);
  let captured = false;
  const { device, store } = await setup((command) => {
    if (command.type === "capture_preview_screenshot") {
      captured = true;
      return { type: "attachment", attachment: fresh };
    }
    if (command.type === "list_preview_screenshots" && captured) {
      return { type: "attachments", attachments: [fresh, ...THREE_SHOTS] };
    }
    return null;
  });
  await store.show(PREVIEW_AGENT);
  await store.capture(5173);
  expect(store.shots()[0]?.id).toBe("new");
  expect(store.capturing()).toBeNull();
  const types = device.sent().map((c) => c.type);
  expect(types.filter((t) => t === "list_preview_screenshots").length).toBe(2);
});

test("a failed capture keeps the daemon message on that port", async () => {
  const text = "No Chrome, Chromium or Edge found on laptop. Install one or set Preview → Browser path.";
  const device = createFakeDevice({
    answer: (command) => {
      if (command.type === "list_preview_servers") {
        return { type: "preview_servers", servers: [...THREE_SERVERS] };
      }
      if (command.type === "list_preview_screenshots") {
        return { type: "attachments", attachments: [] };
      }
      return { type: "done" };
    },
    onOutcome: undefined,
  });
  await connect(device);
  // Fail only the capture: wrap request.
  const real = device.client.request.bind(device.client);
  device.client.request = (command: Command) =>
    command.type === "capture_preview_screenshot"
      ? Promise.resolve({ status: "failure", error: { code: "bad_request", message: text } })
      : real(command);
  const store = createPreviewStore(device.client);
  await store.show(PREVIEW_AGENT);
  await store.capture(5173);
  expect(store.captureErrors()[5173]).toBe(text);
  expect(store.shots().length).toBe(0);
  expect(store.capturing()).toBeNull();
});

test("a load error is kept and retry loads again", async () => {
  const { device, store } = await setup();
  let fail = true;
  const real = device.client.request.bind(device.client);
  device.client.request = (command: Command) =>
    fail && command.type === "list_preview_servers"
      ? Promise.resolve({ status: "failure", error: { code: "internal", message: "daemon busy" } })
      : real(command);
  await store.show(PREVIEW_AGENT);
  expect(store.error()).toBe("daemon busy");
  fail = false;
  await store.retry();
  expect(store.error()).toBeNull();
  expect(store.servers().length).toBe(3);
});

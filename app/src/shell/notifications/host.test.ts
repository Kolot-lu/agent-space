import { expect, test } from "nsh/test";
import { createFakeSidecar, deviceOps } from "../../api";
import { wait } from "../../api/fake-client";
import type { NoticeDto } from "../../generated";
import { createFakeDevice, type FakeDevice } from "../devices/fake-device";
import { project, VPS } from "../devices/fixtures";
import { openDeviceItem } from "../devices/open-item";
import { LOCAL_DEVICE } from "../devices/model";
import { createDeviceRegistry } from "../devices/registry";
import { createNotifyHost } from "./host";
import { parseNoticeId, type NoticeTarget } from "./notice-id";
import type { NotificationPermission, NotificationsPort, StoragePort } from "./ports";

const NOTICE: NoticeDto = {
  id: "n1",
  kind: "task_failed",
  project: "p1",
  agent: "a1",
  title: "Checkout failed",
  body: "In Shop",
};

function memoryStorage(): StoragePort {
  const store = new Map<string, string>();
  return {
    getItem: async (key) => store.get(key) ?? null,
    setItem: async (key, value) => {
      store.set(key, value);
    },
  };
}

async function setup(
  options: { permission?: NotificationPermission; focused?: boolean; storage?: StoragePort } = {},
) {
  const shown: Array<{ id: string; title: string; body: string }> = [];
  const calls = { permission: 0, request: 0 };
  let press: ((press: { id: string }) => void) | null = null;
  const system = { permission: options.permission ?? ("granted" as NotificationPermission) };
  const notifications: NotificationsPort = {
    permission: async () => {
      calls.permission += 1;
      return system.permission;
    },
    requestPermission: async () => {
      calls.request += 1;
      system.permission = "granted";
      return system.permission;
    },
    show: async (shownOptions) => {
      shown.push(shownOptions);
      return true;
    },
    onPress: (listener) => {
      press = listener;
      return () => undefined;
    },
    setBadge: async () => undefined,
  };
  const storage = options.storage ?? memoryStorage();
  const state = { focused: options.focused ?? false, now: 1_000_000_000 };
  const opened: NoticeTarget[] = [];
  const local = createFakeDevice({ answer: () => ({ type: "done" }) });
  local.client.start();
  local.welcome();
  const remotes = new Map<string, FakeDevice>();
  const sidecar = createFakeSidecar({
    devices: [VPS],
    statuses: { [VPS.id]: { state: "online", path: "ssh", rtt_ms: 38 } },
  });
  const registry = createDeviceRegistry({
    localName: "This Mac",
    localClient: () => local.client,
    localVersion: () => "1.0.0",
    createClient: (device, hooks) => {
      const fake = createFakeDevice({
        device: device.id,
        answer: () => ({ type: "done" }),
        onWelcome: hooks.onWelcome,
        onOutcome: hooks.onOutcome,
      });
      remotes.set(device.id, fake);
      return fake.client;
    },
    onReconnected: () => undefined,
  });
  await registry.attach(sidecar, deviceOps(sidecar));
  remotes.get(VPS.id)?.welcome();
  await wait(0);
  const host = createNotifyHost({
    notifications,
    storage,
    focused: () => state.focused,
    registry: () => registry,
    onOpen: (target) => opened.push(target),
    now: () => state.now,
  });
  await host.start();
  return { host, shown, calls, system, state, opened, local, remote: remotes.get(VPS.id)!, sidecar, press: () => press! };
}

test("a notice from a remote device shows with the device name", async () => {
  const fx = await setup();
  fx.remote.push({ type: "notice_raised", ...NOTICE });
  await wait(0);
  expect(fx.shown.length).toBe(1);
  expect(fx.shown[0]!.title).toBe("vps-hetzner: Checkout failed");
  expect(fx.shown[0]!.body).toBe("In Shop");
});

test("a notice from this device shows without a prefix", async () => {
  const fx = await setup();
  fx.local.push({ type: "notice_raised", ...NOTICE });
  await wait(0);
  expect(fx.shown[0]!.title).toBe("Checkout failed");
});

test("nothing shows while the window is in front or without the permission", async () => {
  for (const options of [{ focused: true }, { permission: "denied" as const }]) {
    const fx = await setup(options);
    fx.remote.push({ type: "notice_raised", ...NOTICE });
    await wait(0);
    expect(fx.shown.length).toBe(0);
  }
});

test("nothing shows for a device whose switch is off", async () => {
  const fx = await setup();
  fx.host.prefs.setOn(VPS.id, false);
  fx.remote.push({ type: "notice_raised", ...NOTICE });
  fx.local.push({ type: "notice_raised", ...NOTICE });
  await wait(0);
  expect(fx.shown.map((s) => s.title)).toEqual(["Checkout failed"]);
});

test("pressing a notification routes to the item on that device", async () => {
  const fx = await setup();
  fx.remote.push({ type: "notice_raised", ...NOTICE });
  await wait(0);
  fx.press()({ id: fx.shown[0]!.id });
  expect(fx.opened).toEqual([{ device: VPS.id, project: "p1", agent: "a1" }]);
  expect(parseNoticeId("something else")).toBeNull();
});

test("a pressed question notification points at the question, not only the agent", async () => {
  const fx = await setup();
  fx.remote.push({ type: "notice_raised", ...NOTICE, id: "n2", kind: "needs_input", question: "q1" });
  await wait(0);
  fx.press()({ id: fx.shown[0]!.id });
  expect(fx.opened).toEqual([{ device: VPS.id, project: "p1", agent: "a1", questionId: "q1" }]);

  const calls: string[] = [];
  openDeviceItem(
    {
      projects: () => [project("p1", "shop-api", "/srv/shop")],
      projectDeviceNote: () => undefined,
      openProject: () => calls.push("project"),
      openAgent: (agent) => calls.push(`agent:${agent}`),
      openQuestion: (question) => calls.push(`question:${question}`),
    },
    fx.opened[0]!,
  );
  await wait(0);
  expect(calls).toEqual(["project", "question:q1"]);
});

test("starting never asks for the permission", async () => {
  const fx = await setup({ permission: "default" });
  expect(fx.calls.request).toBe(0);
  expect(fx.host.permission()).toBe("default");
  await fx.host.requestPermission();
  expect(fx.calls.request).toBe(1);
  expect(fx.host.permission()).toBe("granted");
});

test("a device offline for more than ten minutes notifies once", async () => {
  const fx = await setup();
  const since = fx.state.now - 11 * 60_000;
  fx.sidecar.emit({
    type: "device_status_changed",
    device: VPS.id,
    status: { state: "offline", since, error: "timed out" },
  });
  fx.host.tick();
  fx.host.tick();
  await wait(0);
  expect(fx.shown.length).toBe(1);
  expect(fx.shown[0]!.title).toBe("vps-hetzner is offline");
});

test("a short outage and a switched-off offline alert stay quiet", async () => {
  const fx = await setup();
  fx.sidecar.emit({
    type: "device_status_changed",
    device: VPS.id,
    status: { state: "offline", since: fx.state.now - 60_000, error: "x" },
  });
  fx.host.tick();
  expect(fx.shown.length).toBe(0);
  fx.host.prefs.setOfflineOn(false);
  fx.state.now += 20 * 60_000;
  fx.host.tick();
  expect(fx.shown.length).toBe(0);
  expect(LOCAL_DEVICE).toBe("this-device");
});

test("switches persist across restarts", async () => {
  const storage = memoryStorage();
  const { createOsPrefs } = await import("./os-prefs");
  const first = createOsPrefs(storage);
  first.setOn("dev-vps", false);
  first.setOfflineOn(false);
  await wait(0);
  const second = createOsPrefs(storage);
  await second.load();
  expect(second.isOn("dev-vps")).toBe(false);
  expect(second.isOn("this-device")).toBe(true);
  expect(second.offlineOn()).toBe(false);
});

test("turning notifications on is offered only while the system can still ask", async () => {
  for (const permission of ["granted", "denied", "unavailable"] as const) {
    const fx = await setup({ permission });
    expect(fx.host.offersToTurnOn()).toBe(false);
    fx.host.dispose();
  }
  const fx = await setup({ permission: "default" });
  expect(fx.host.offersToTurnOn()).toBe(true);
  expect(fx.calls.request).toBe(0);
  fx.host.dispose();
});

test("either answer is remembered, and only Turn on asks the system", async () => {
  for (const turnOn of [true, false]) {
    const storage = memoryStorage();
    const first = await setup({ permission: "default", storage });
    first.host.answerHint(turnOn);
    // asked inside the press itself, not after a wait
    expect(first.calls.request).toBe(turnOn ? 1 : 0);
    expect(first.host.offersToTurnOn()).toBe(false);
    first.host.dispose();
    await wait(0);
    const again = await setup({ permission: "default", storage });
    expect(again.host.offersToTurnOn()).toBe(false);
    again.host.dispose();
  }
});

test("the permission is read again, without asking, and the gate follows", async () => {
  const fx = await setup({ permission: "denied" });
  fx.remote.push({ type: "notice_raised", ...NOTICE });
  await wait(0);
  expect(fx.shown.length).toBe(0);
  fx.system.permission = "granted";
  await fx.host.refreshPermission();
  expect(fx.host.permission()).toBe("granted");
  expect(fx.calls.request).toBe(0);
  fx.remote.push({ type: "notice_raised", ...NOTICE, id: "n9" });
  await wait(0);
  expect(fx.shown.length).toBe(1);
});

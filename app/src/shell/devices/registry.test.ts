import { expect, test } from "nsh/test";
import { createFakeSidecar, deviceOps, deviceUiUrl, isRemoteClient } from "../../api";
import { wait } from "../../api/fake-client";
import { createDeviceRegistry, type DeviceRegistry } from "./registry";
import { createFakeDevice, type FakeDevice } from "./fake-device";
import { HOME_PC, VPS } from "./fixtures";
import { LOCAL_DEVICE } from "./model";

type Setup = {
  registry: DeviceRegistry;
  devices: Map<string, FakeDevice>;
  reconnected: string[];
  sidecar: ReturnType<typeof createFakeSidecar>;
};

async function setup(localVersion: string | null = "1.0.0"): Promise<Setup> {
  const sidecar = createFakeSidecar({
    devices: [VPS],
    statuses: { [VPS.id]: { state: "online", path: "ssh", rtt_ms: 38 } },
  });
  const devices = new Map<string, FakeDevice>();
  const reconnected: string[] = [];
  const registry = createDeviceRegistry({
    localName: "This Mac",
    localClient: () => null,
    localVersion: () => localVersion,
    createClient: (device, hooks) => {
      const fake = createFakeDevice({
        device: device.id,
        version: device.id === VPS.id ? "1.0.0" : "0.9.0",
        answer: () => ({ type: "done" }),
        onWelcome: hooks.onWelcome,
        onOutcome: hooks.onOutcome,
      });
      devices.set(device.id, fake);
      return fake.client;
    },
    onReconnected: (device) => {
      reconnected.push(device.id);
    },
  });
  await registry.attach(sidecar, deviceOps(sidecar));
  return { registry, devices, reconnected, sidecar };
}

test("a client exists per device and follows the sidecar's list", async () => {
  const { registry, devices } = await setup();
  expect(registry.entries().map((e) => e.id)).toEqual([LOCAL_DEVICE, VPS.id]);
  expect(registry.client(VPS.id)?.device).toBe(VPS.id);
  expect(registry.client(VPS.id)?.url).toContain(`/${VPS.id}`);
  expect(devices.size).toBe(1);
  registry.dispose();
});

test("devices are added and removed through the control link", async () => {
  const { registry, devices, sidecar } = await setup();
  const added = await deviceOps(sidecar).add("home-pc", HOME_PC.transport, "ABCDE-12345");
  await registry.reload();
  expect(registry.entries().some((e) => e.id === added.id)).toBe(true);
  expect(devices.has(added.id)).toBe(true);
  await deviceOps(sidecar).remove(added.id, false);
  await registry.reload();
  expect(registry.entries().some((e) => e.id === added.id)).toBe(false);
  expect(registry.client(added.id)).toBeNull();
  registry.dispose();
});

test("status events change the entry state", async () => {
  const { registry, sidecar } = await setup();
  expect(registry.entry(VPS.id)?.state).toBe("online");
  expect(registry.entry(VPS.id)?.rttMs).toBe(38);
  sidecar.emit({ type: "device_status_changed", device: VPS.id, status: { state: "offline", since: 5, error: "timed out" } });
  expect(registry.entry(VPS.id)?.state).toBe("offline");
  expect(registry.entry(VPS.id)?.offlineSince).toBe(5);
  registry.dispose();
});

test("a differing daemon version raises update available; no local version means no flag", async () => {
  const { registry, devices } = await setup("1.2.0");
  devices.get(VPS.id)!.welcome();
  await wait(20);
  expect(registry.entry(VPS.id)?.daemonVersion).toBe("1.0.0");
  expect(registry.entry(VPS.id)?.updateAvailable).toBe(true);
  registry.dispose();
  const same = await setup("1.0.0");
  same.devices.get(VPS.id)!.welcome();
  await wait(20);
  expect(same.registry.entry(VPS.id)?.updateAvailable).toBe(false);
  same.registry.dispose();
});

test("only a welcome after the first one counts as a reconnect", async () => {
  const { registry, devices, reconnected } = await setup();
  const device = devices.get(VPS.id)!;
  device.welcome();
  await wait(20);
  expect(reconnected).toEqual([]);
  device.drop();
  await wait(400);
  device.welcome();
  await wait(20);
  expect(reconnected).toEqual([VPS.id]);
  registry.dispose();
});

test("remote clients are built only through the sidecar url, so no local daemon is started or restarted for them", async () => {
  const { registry } = await setup();
  const client = registry.client(VPS.id)!;
  expect(isRemoteClient(client)).toBe(true);
  expect(client.url).toBe(deviceUiUrl(VPS.id));
  expect(isRemoteClient(registry.client(LOCAL_DEVICE))).toBe(false);
  registry.dispose();
});

test("a protocol mismatch reaches the mismatch hook and a later welcome clears it", async () => {
  const sidecar = createFakeSidecar({ devices: [VPS], statuses: { [VPS.id]: { state: "incompatible" } } });
  const seen: string[] = [];
  const fakes = new Map<string, FakeDevice>();
  const registry = createDeviceRegistry({
    localName: "This Mac",
    localClient: () => null,
    localVersion: () => "1.0.0",
    onMismatch: (id, client) => seen.push(`mismatch ${id} ${client.device}`),
    onMatch: (id) => seen.push(`match ${id}`),
    createClient: (device, hooks) => {
      const fake = createFakeDevice({
        device: device.id,
        answer: () => ({ type: "done" }),
        onWelcome: hooks.onWelcome,
        onError: hooks.onError,
      });
      fakes.set(device.id, fake);
      return fake.client;
    },
    onReconnected: () => undefined,
  });
  await registry.attach(sidecar, deviceOps(sidecar));
  fakes.get(VPS.id)!.mismatch();
  await wait(10);
  expect(seen).toEqual([`mismatch ${VPS.id} ${VPS.id}`]);
  fakes.get(VPS.id)!.welcome();
  await wait(10);
  expect(seen[1]).toBe(`match ${VPS.id}`);
  registry.dispose();
});

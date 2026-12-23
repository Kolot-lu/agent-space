import { expect, test } from "nsh/test";
import type { DevicePermission } from "../../generated";
import { currentDevice } from "./current-device";
import { createFakeDevice } from "./fake-device";
import { LOCAL_DEVICE, type DeviceEntry } from "./model";

const entry = (id: string, name: string): DeviceEntry => ({
  id,
  name,
  local: id === LOCAL_DEVICE,
  state: "online",
  path: null,
  rttMs: null,
  offlineSince: null,
  lastSeen: null,
  daemonVersion: null,
  updateAvailable: false,
});

const registry = (permission: DevicePermission) => ({
  entry: (id: string) => (id === "dev-vps" ? entry(id, "vps-hetzner") : undefined),
  permissionOf: (id: string) => (id === "dev-vps" ? permission : null),
});

const clientOf = (device?: string) =>
  createFakeDevice({ device, answer: () => ({ type: "done" }) }).client;

test("a remote session gives the device name and its permission", () => {
  expect(currentDevice(registry("view_only"), clientOf("dev-vps"))).toEqual({
    name: "vps-hetzner",
    viewOnly: true,
  });
  expect(currentDevice(registry("full"), clientOf("dev-vps"))).toEqual({
    name: "vps-hetzner",
    viewOnly: false,
  });
});

test("this device and unknown devices give nothing", () => {
  expect(currentDevice(registry("full"), clientOf())).toBeUndefined();
  expect(currentDevice(registry("full"), clientOf("dev-gone"))).toBeUndefined();
});

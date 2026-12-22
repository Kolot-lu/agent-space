import { expect, test } from "nsh/test";
import { createFakeSidecar } from "../../api";
import { projectDeviceList } from "../project-devices";
import { createDeviceSession } from "./device-session";
import { createFakeDevice } from "./fake-device";
import { HOME_PC, VPS } from "./fixtures";
import { ALL_DEVICES, LOCAL_DEVICE, statusText, summaryText, type DeviceEntry } from "./model";

const entry = (over: Partial<DeviceEntry>): DeviceEntry => ({
  id: "d",
  name: "d",
  local: false,
  state: "online",
  path: "direct",
  rttMs: 38,
  offlineSince: null,
  lastSeen: null,
  daemonVersion: null,
  updateAvailable: false,
  ...over,
});

test("status text per state", () => {
  expect(statusText(entry({ local: true }), 0)).toBe("local");
  expect(statusText(entry({}), 0)).toBe("direct · 38 ms");
  expect(statusText(entry({ path: "iroh_relayed" }), 0)).toBe("relay · 38 ms");
  expect(statusText(entry({ state: "offline", lastSeen: 0 }), 2 * 3_600_000)).toBe("offline · 2h");
});

test("summary counts online and offline", () => {
  const list = [entry({}), entry({}), entry({ state: "offline" })];
  expect(summaryText(list)).toBe("2 online · 1 offline");
});

test("the switcher filters entries and project badges mark remote devices", async () => {
  const sidecar = createFakeSidecar({
    devices: [VPS, HOME_PC],
    statuses: {
      [VPS.id]: { state: "online", path: "ssh", rtt_ms: 5 },
      [HOME_PC.id]: { state: "offline", since: 1, error: "x" },
    },
  });
  const session = createDeviceSession({
    localName: "This Mac",
    localClient: () => null,
    localVersion: () => null,
    connect: async () => ({ sidecar, token: "t" }),
    createClient: (device) => createFakeDevice({ device: device.id, answer: () => ({ type: "done" }) }).client,
  });
  expect(session.hasRemote()).toBe(false);
  await session.start();
  expect(session.hasRemote()).toBe(true);
  expect(session.filter()).toBe(ALL_DEVICES);
  expect(session.visibleEntries().length).toBe(3);
  expect(session.offline().map((e) => e.id)).toEqual([HOME_PC.id]);
  session.select(VPS.id);
  expect(session.visibleEntries().map((e) => e.id)).toEqual([VPS.id]);
  const list = projectDeviceList(session.registry.entries());
  expect(list.map((d) => [d.name, d.remote, d.online])).toEqual([
    ["This Mac", false, false],
    ["vps-hetzner", true, true],
    ["home-pc", true, false],
  ]);
  expect(LOCAL_DEVICE).toBe(list[0]!.id);
  session.dispose();
});

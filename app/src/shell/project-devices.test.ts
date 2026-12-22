import { expect, test } from "nsh/test";
import { signal } from "nsh";
import type { Project } from "../generated";
import { createFakeDevice } from "./devices/fake-device";
import { project } from "./devices/fixtures";
import { ALL_DEVICES, LOCAL_DEVICE, type DeviceEntry } from "./devices/model";
import { createProjectDevices } from "./project-devices";

const entry = (id: string, local: boolean): DeviceEntry => ({
  id,
  name: id,
  local,
  state: "online",
  path: null,
  rttMs: null,
  offlineSince: null,
  lastSeen: null,
  daemonVersion: null,
  updateAvailable: false,
});

async function open(list: Project[]) {
  const fake = createFakeDevice({ answer: () => ({ type: "projects", projects: list }) });
  fake.client.start();
  await new Promise((resolve) => setTimeout(resolve, 20));
  fake.welcome();
  await new Promise((resolve) => setTimeout(resolve, 20));
  return fake.client;
}

test("projects of every device are combined, tagged and filtered by the switcher", async () => {
  const local = await open([project("p-local", "agent-space", "/Users/me/agent-space")]);
  const remote = await open([project("p-remote", "shop-api", "/srv/shop-api")]);
  const filter = signal(ALL_DEVICES);
  const projects = signal<Project[] | null>(null);
  const devices = createProjectDevices({
    entries: () => [entry(LOCAL_DEVICE, true), entry("vps", false)],
    clientOf: (id) => (id === LOCAL_DEVICE ? local : remote),
    filter,
    projects,
    projectsError: signal<string | null>(null),
    projectsLoading: signal(false),
  });
  await devices.loadAll();
  expect(devices.visible()?.map((p) => p.id)).toEqual(["p-local", "p-remote"]);
  expect(devices.deviceOf("p-remote")).toBe("vps");
  expect(devices.deviceOf("p-local")).toBe(LOCAL_DEVICE);
  filter.set("vps");
  expect(devices.visible()?.map((p) => p.id)).toEqual(["p-remote"]);
  filter.set(LOCAL_DEVICE);
  expect(devices.visible()?.map((p) => p.id)).toEqual(["p-local"]);
  local.dispose();
  remote.dispose();
});

import { expect, test } from "nsh/test";
import { createFakeSidecar, deviceOps, type DaemonClient } from "../../api";
import { createDeviceSession } from "./device-session";
import { ALL_DEVICES } from "./model";
import { createFakeDevice } from "./fake-device";
import { VPS } from "./fixtures";

const settle = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

function sessionWithSidecar() {
  const sidecar = createFakeSidecar({ devices: [VPS], statuses: { [VPS.id]: { state: "online", path: "ssh", rtt_ms: 5 } } });
  const local = { status: "open" } as { status: DaemonClient["status"] };
  let ensured = 0;
  const session = createDeviceSession({
    localName: "This Mac",
    localClient: () => local as DaemonClient,
    localVersion: () => null,
    connect: async () => ({ sidecar, token: "t" }),
    ensureSidecar: async () => {
      ensured += 1;
    },
    createClient: (device) => createFakeDevice({ device: device.id, answer: () => ({ type: "done" }) }).client,
  });
  return { session, sidecar, local, ensured: () => ensured };
}

test("a sidecar that exited with its daemon is started again once the daemon answers", async () => {
  const { session, sidecar, local, ensured } = sessionWithSidecar();
  await session.start();
  expect(ensured()).toBe(0);

  local.status = "closed";
  sidecar.setLink(false);
  await settle();
  expect(ensured()).toBe(0);

  local.status = "open";
  await session.start();
  expect(ensured()).toBe(1);
  session.dispose();
});

test("a sidecar lost while the daemon runs is started again", async () => {
  const { session, sidecar, ensured } = sessionWithSidecar();
  await session.start();
  sidecar.setLink(false);
  await settle();
  expect(ensured()).toBe(1);
  sidecar.setLink(true);
  await settle();
  expect(ensured()).toBe(1);
  session.dispose();
  sidecar.setLink(false);
  await settle();
  expect(ensured()).toBe(1);
});

test("a failed restart shows the link error", async () => {
  const sidecar = createFakeSidecar();
  const session = createDeviceSession({
    localName: "This Mac",
    localClient: () => ({ status: "open" }) as DaemonClient,
    localVersion: () => null,
    connect: async () => ({ sidecar, token: "t" }),
    ensureSidecar: async () => {
      throw new Error("sidecar did not start");
    },
  });
  await session.start();
  await session.start();
  expect(session.linkError()).toBe("sidecar did not start");
  session.dispose();
});

test("after the local client is replaced, permission and question changes are watched on the new one", async () => {
  const sidecar = createFakeSidecar();
  const first = createFakeDevice({ answer: () => ({ type: "done" }) });
  const second = createFakeDevice({ answer: () => ({ type: "done" }) });
  for (const device of [first, second]) {
    device.client.start();
    await settle();
    device.welcome();
  }
  let current = first;
  const session = createDeviceSession({
    localName: "This Mac",
    localClient: () => current.client,
    localVersion: () => null,
    connect: async () => ({ sidecar, token: "t" }),
    ensureSidecar: async () => undefined,
  });
  session.syncWatchers();
  await settle();
  current = second;
  first.client.dispose();
  session.syncWatchers();
  await settle();

  for (const event of [{ type: "permission_saved" }, { type: "question_changed" }]) {
    const before = second.sent().length;
    second.push(event);
    await settle();
    expect(second.sent().length > before).toBe(true);
  }
  session.dispose();
  second.client.dispose();
});

test("a refresh after a device was removed drops it and shows all devices again", async () => {
  const { session, sidecar } = sessionWithSidecar();
  await session.start();
  session.select(VPS.id);
  await deviceOps(sidecar).remove(VPS.id, false);
  await session.refresh();
  expect(session.hasRemote()).toBe(false);
  expect(session.filter()).toBe(ALL_DEVICES);
  session.dispose();
});

test("the first device appears after a refresh, and overlapping refreshes connect once", async () => {
  const sidecar = createFakeSidecar({ devices: [VPS] });
  let stored = false;
  let connects = 0;
  const session = createDeviceSession({
    localName: "This Mac",
    localClient: () => ({ status: "closed" }) as DaemonClient,
    localVersion: () => null,
    connect: async () => {
      connects += 1;
      await settle();
      return stored ? { sidecar, token: "t" } : null;
    },
    createClient: (device) => createFakeDevice({ device: device.id, answer: () => ({ type: "done" }) }).client,
  });
  await session.start();
  expect(session.hasRemote()).toBe(false);

  stored = true;
  connects = 0;
  await Promise.all([session.refresh(), session.start(), session.refresh()]);
  expect(session.hasRemote()).toBe(true);
  expect(connects).toBe(1);
  session.dispose();
});

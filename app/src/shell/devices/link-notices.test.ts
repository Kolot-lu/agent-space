import { expect, test } from "nsh/test";
import { signal } from "nsh";
import { createFakeDevice } from "./fake-device";
import { createLinkNotices } from "./link-notices";
import type { DeviceEntry } from "./model";

const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

const entry = (state: DeviceEntry["state"]): DeviceEntry => ({
  id: "vps",
  name: "vps",
  local: false,
  state,
  path: null,
  rttMs: null,
  offlineSince: null,
  lastSeen: null,
  daemonVersion: null,
  updateAvailable: false,
});

test("only a link that was up and stays gone is reported as reconnecting", async () => {
  const fake = createFakeDevice({ device: "vps", answer: () => ({ type: "done" }) });
  fake.client.start();
  const state = signal<DeviceEntry["state"]>("connecting");
  const notices = createLinkNotices({
    entries: () => [entry(state())],
    clientOf: () => fake.client,
    active: () => "other",
    lostAfterMs: 100,
  });
  // the first connection is not mentioned, however long it takes
  await pause(250);
  expect(notices().length).toBe(0);

  fake.welcome();
  state.set("online");
  await pause(20);
  state.set("connecting");
  await pause(20);
  expect(notices().length).toBe(0);
  await pause(200);
  expect(notices().map((n) => n.text)).toEqual(["Reconnecting to vps…"]);

  state.set("online");
  await pause(20);
  expect(notices().length).toBe(0);
  fake.client.dispose();
});

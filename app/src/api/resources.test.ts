import { expect, test } from "nsh/test";
import type { ResourceView } from "../generated";
import { exchange, openedClient } from "./fake-client";
import {
  getResources,
  onResourcesChanged,
  setDeviceProfile,
  setFastIndexing,
  useAutomaticLimits,
} from "./resources";

const VIEW: ResourceView = {
  facts: {
    logical_cpus: 10,
    ram_total_bytes: 32 * 1024 * 1024 * 1024,
    on_battery: true,
    has_battery: true,
    desktop_session: true,
  },
  detected: "personal",
  budget: {
    profile: "personal",
    source: "detected",
    heavy_cap: 2,
    background_threads: 4,
    reserve_cpu_percent: 25,
    reserve_ram_percent: 15,
  },
  limits_mode: "auto",
  limits: {
    heavy_cap: 2,
    min_ram_available_percent: 15,
    max_cpu_percent: 75,
    act_ram_percent: 92,
    memory_policy: "ask",
  },
  auto_limits: {
    heavy_cap: 2,
    min_ram_available_percent: 15,
    max_cpu_percent: 75,
    act_ram_percent: 92,
    memory_policy: "ask",
  },
  background: { state: "paused", reason: { reason: "on_battery" } },
  fast_indexing: true,
  index_pace: "throttled",
};

test("resources commands send the protocol payloads", async () => {
  const { client, socket } = await openedClient();
  const getPending = getResources(client);
  expect(
    await exchange(socket, getPending, {
      status: "success",
      output: { type: "resources", view: VIEW },
    }),
  ).toEqual({ type: "get_resources" });
  await expect(getPending).resolves.toEqual(VIEW);

  const setPending = setDeviceProfile(client, "dedicated");
  expect(
    await exchange(socket, setPending, {
      status: "success",
      output: { type: "resources", view: VIEW },
    }),
  ).toEqual({ type: "set_device_profile", profile: "dedicated" });

  const detectPending = setDeviceProfile(client, null);
  expect(
    await exchange(socket, detectPending, {
      status: "success",
      output: { type: "resources", view: VIEW },
    }),
  ).toEqual({ type: "set_device_profile", profile: null });

  const autoPending = useAutomaticLimits(client);
  expect(
    await exchange(socket, autoPending, {
      status: "success",
      output: { type: "resources", view: VIEW },
    }),
  ).toEqual({ type: "use_automatic_limits" });

  const fastPending = setFastIndexing(client, false);
  expect(
    await exchange(socket, fastPending, {
      status: "success",
      output: { type: "resources", view: VIEW },
    }),
  ).toEqual({ type: "set_fast_indexing", enabled: false });

  client.dispose();
});

test("onResourcesChanged forwards the snapshot", async () => {
  const { client, socket } = await openedClient();
  const seen: ResourceView[] = [];
  const off = onResourcesChanged(client, (view) => seen.push(view));
  socket.simulateMessage(
    JSON.stringify({
      type: "event",
      event: { type: "resources_changed", view: VIEW },
    }),
  );
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(seen).toEqual([VIEW]);
  off();
  client.dispose();
});

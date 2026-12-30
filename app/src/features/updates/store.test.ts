import { expect, test } from "nsh/test";
import { wait } from "../../api/fake-client";
import { createUpdateFake } from "./fake-daemon";
import { boundUpdateStore } from "./test-support";
import { READY, DRAINING, APPLIED, sampleStatus } from "./fixtures";
import { createUpdateHub, createUpdateStore } from "./store";

const boundStore = boundUpdateStore;

test("loads the status on bind and follows UpdateStateChanged", async () => {
  const { fake, store } = await boundStore(READY);
  expect(store.status()?.phase).toBe("ready");
  fake.push(DRAINING);
  await wait(10);
  expect(store.status()?.phase).toBe("draining");
  expect(store.status()?.waiting_for.length).toBe(3);
});

test("apply, force apply and cancel send the commands and take the answer", async () => {
  const { fake, store } = await boundStore(READY);
  expect(await store.apply("0.8.0")).toBe(true);
  expect(store.status()?.phase).toBe("applying");
  expect(await store.apply("0.8.0", true)).toBe(true);
  fake.push(DRAINING);
  await wait(10);
  expect(await store.cancel()).toBe(true);
  expect(store.status()?.phase).toBe("ready");
  const log = fake.commandLog().split("\n").map((line) => JSON.parse(line));
  expect(log.filter((c) => c.type === "apply_update")).toEqual([
    { type: "apply_update", version: "0.8.0", force: false },
    { type: "apply_update", version: "0.8.0", force: true },
  ]);
  expect(log.some((c) => c.type === "cancel_update")).toBe(true);
});

test("setSettings merges into the current settings", async () => {
  const { fake, store } = await boundStore(READY);
  await store.setSettings({ install: "manual" });
  expect(store.status()?.settings).toEqual({ check: true, install: "manual" });
  await store.setSettings({ check: false });
  expect(fake.status().settings).toEqual({ check: false, install: "manual" });
});

test("check asks the daemon and updates the last check time", async () => {
  const { store } = await boundStore(sampleStatus());
  const before = store.status()?.last_check_at;
  expect(await store.check()).toBe(true);
  expect(store.status()?.last_check_at).not.toBe(before);
});

test("a dismissed result stays hidden until a newer one arrives", async () => {
  const { fake, store } = await boundStore(APPLIED);
  expect(store.visibleResult()?.outcome.type).toBe("applied");
  store.dismissResult();
  expect(store.visibleResult()).toEqual(null);
  fake.push({ ...APPLIED, last_result: { ...APPLIED.last_result!, at: APPLIED.last_result!.at + 10 } });
  await wait(10);
  expect(store.visibleResult()?.outcome.type).toBe("applied");
});

test("subscribers hear every status and a failed command keeps the error", async () => {
  const { fake, store } = await boundStore(READY);
  const seen: string[] = [];
  store.subscribe((status) => seen.push(status.phase));
  fake.push(DRAINING);
  await wait(10);
  expect(seen).toEqual(["draining"]);
  const unbound = createUpdateStore();
  expect(await unbound.apply("0.8.0")).toBe(false);
});

test("the hub keeps one store per device and rebinds on a new client", async () => {
  const a = createUpdateFake(READY);
  const b = createUpdateFake(sampleStatus());
  await wait(20);
  const hub = createUpdateHub();
  const first = hub.of("vps", a.client);
  expect(hub.of("vps", a.client)).toBe(first);
  await wait(20);
  expect(first?.status()?.phase).toBe("ready");
  expect(hub.of("vps", b.client)).toBe(first);
  await wait(20);
  expect(first?.status()?.phase).toBe("idle");
  expect(hub.of("none", null)).toEqual(null);
  hub.dispose();
});

test("a dismissed result stays dismissed after a reload; a newer one shows again", async () => {
  const saved = new Map<string, string>();
  const storage = {
    getItem: async (key: string) => saved.get(key) ?? null,
    setItem: async (key: string, value: string) => void saved.set(key, value),
  };
  const fake = createUpdateFake(APPLIED);
  await wait(20);
  const first = createUpdateStore({ storage, key: "vps" });
  first.bind(fake.client);
  await wait(20);
  first.dismissResult();
  await wait(5);
  const reloaded = createUpdateStore({ storage, key: "vps" });
  reloaded.bind(fake.client);
  await wait(30);
  expect(reloaded.visibleResult()).toEqual(null);
  const other = createUpdateStore({ storage, key: "home" });
  other.bind(fake.client);
  await wait(30);
  expect(other.visibleResult()?.outcome.type).toBe("applied");
  fake.push({ ...APPLIED, last_result: { ...APPLIED.last_result!, at: APPLIED.last_result!.at + 10 } });
  await wait(10);
  expect(reloaded.visibleResult()?.outcome.type).toBe("applied");
});

test("refreshIfStale asks for a new check only when the last one is old and the daemon can install", async () => {
  const stale = await boundStore(sampleStatus({ last_check_at: 1_000 }));
  await stale.store.refreshIfStale(3600, 100_000);
  expect(stale.fake.commandLog()).toContain("check_for_update");

  const fresh = await boundStore(sampleStatus({ last_check_at: 99_000 }));
  await fresh.store.refreshIfStale(3600, 100_000);
  expect(fresh.fake.commandLog()).not.toContain("check_for_update");

  const dev = await boundStore(sampleStatus({ last_check_at: 1_000, can_install: false, cannot_install_reason: "dev" }));
  await dev.store.refreshIfStale(3600, 100_000);
  expect(dev.fake.commandLog()).not.toContain("check_for_update");
});

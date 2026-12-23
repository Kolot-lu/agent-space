import { expect, test } from "nsh/test";
import { createFakeSidecar, forwardOps } from "../../api";
import { REMOTE_DEVICE, forward } from "./fixtures";
import { createForwardsStore } from "./forwards-store";

const tick = (): Promise<void> => new Promise((resolve) => setTimeout(resolve, 20));

function setup(options: Parameters<typeof createFakeSidecar>[0] = {}) {
  const sidecar = createFakeSidecar(options);
  const store = createForwardsStore(forwardOps(sidecar), REMOTE_DEVICE);
  return { sidecar, store };
}

test("show lists the forwards of the device", async () => {
  const { store, sidecar } = setup({
    forwards: [forward({ remote_port: 5173 }), forward({ remote_port: 9000, device: "other" })],
  });
  store.show();
  await tick();
  expect(store.records().map((r) => r.remote_port)).toEqual([5173]);
  expect(sidecar.log()).toEqual([{ type: "list_forwards", device: REMOTE_DEVICE }]);
});

test("forwards_changed of this device refreshes, of another device does not", async () => {
  const { store, sidecar } = setup();
  store.show();
  await tick();
  sidecar.setForwards([forward({ remote_port: 8080, state: "opening" })]);
  sidecar.emit({ type: "forwards_changed", device: "other" });
  await tick();
  expect(store.records()).toEqual([]);
  sidecar.emit({ type: "forwards_changed", device: REMOTE_DEVICE });
  await tick();
  expect(store.forwardOf(8080)?.state).toBe("opening");
  store.hide();
  sidecar.setForwards([]);
  sidecar.emit({ type: "forwards_changed", device: REMOTE_DEVICE });
  await tick();
  expect(store.forwardOf(8080)?.state).toBe("opening");
});

test("open shows the record and clears busy; close removes it", async () => {
  const { store, sidecar } = setup();
  store.show();
  await tick();
  const pending = store.open(5173);
  expect(store.busy()[5173]).toBe(true);
  await pending;
  expect(store.busy()[5173]).toBeUndefined();
  expect(store.forwardOf(5173)?.state).toBe("open");
  await store.close(5173);
  expect(store.forwardOf(5173)).toBeUndefined();
  expect(sidecar.log().map((r) => r.type)).toEqual([
    "list_forwards",
    "open_forward",
    "close_forward",
  ]);
});

test("a refused open keeps the sidecar message, a new try clears it", async () => {
  const { store } = setup({ forwardError: "view-only device" });
  store.show();
  await tick();
  await store.open(5173);
  expect(store.errors()[5173]).toContain("view-only device");
  expect(store.forwardOf(5173)).toBeUndefined();
  expect(store.busy()[5173]).toBeUndefined();
  const pending = store.open(5173);
  expect(store.errors()[5173]).toBeUndefined();
  await pending;
});

test("a closed record with an error stays visible; one without does not", async () => {
  const { store } = setup({
    forwards: [
      forward({ remote_port: 5173, state: "closed", error: "port is not allowed" }),
      forward({ remote_port: 8080, state: "closed" }),
    ],
  });
  store.show();
  await tick();
  expect(store.forwardOf(5173)?.error).toBe("port is not allowed");
  expect(store.forwardOf(8080)).toBeUndefined();
});

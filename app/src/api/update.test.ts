import { expect, test } from "nsh/test";
import type { UpdateStatus } from "../generated";
import { exchange, openedClient, wait } from "./fake-client";
import {
  applyUpdate,
  cancelUpdate,
  checkForUpdate,
  getUpdateStatus,
  onUpdateStateChanged,
  setUpdateSettings,
} from "./update";

const STATUS: UpdateStatus = {
  current: "1.1.0",
  phase: "ready",
  available: "1.2.0",
  progress: null,
  can_install: true,
  cannot_install_reason: null,
  waiting_for: [],
  last_check_at: 1_798_000_000,
  last_result: null,
  settings: { check: true, install: "when_idle" },
};

const reply = (status: UpdateStatus) => ({
  status: "success" as const,
  output: { type: "update_status" as const, status },
});

test("status, check, apply and cancel map to their commands", async () => {
  const { client, socket } = await openedClient();

  const get = getUpdateStatus(client);
  expect(await exchange(socket, get, reply(STATUS))).toEqual({ type: "get_update_status" });
  await expect(get).resolves.toEqual(STATUS);

  const check = checkForUpdate(client);
  expect(await exchange(socket, check, reply(STATUS))).toEqual({ type: "check_for_update" });
  await expect(check).resolves.toEqual(STATUS);

  const apply = applyUpdate(client, "1.2.0");
  expect(await exchange(socket, apply, reply({ ...STATUS, phase: "applying" }))).toEqual({
    type: "apply_update",
    version: "1.2.0",
    force: false,
  });
  await expect(apply).resolves.toMatchObject({ phase: "applying" });

  const forced = applyUpdate(client, "1.2.0", true);
  expect(await exchange(socket, forced, reply(STATUS))).toEqual({
    type: "apply_update",
    version: "1.2.0",
    force: true,
  });
  await forced;

  const cancel = cancelUpdate(client);
  expect(await exchange(socket, cancel, reply(STATUS))).toEqual({ type: "cancel_update" });
  await cancel;
  client.dispose();
});

test("setUpdateSettings sends the struct and returns the saved settings", async () => {
  const { client, socket } = await openedClient();
  const settings = { check: false, install: "manual" as const };
  const pending = setUpdateSettings(client, settings);
  expect(
    await exchange(socket, pending, {
      status: "success",
      output: { type: "update_settings", settings },
    }),
  ).toEqual({ type: "set_update_settings", settings });
  await expect(pending).resolves.toEqual(settings);
  client.dispose();
});

test("a failed command rejects with the daemon error", async () => {
  const { client, socket } = await openedClient();
  const pending = applyUpdate(client, "9.9.9");
  pending.catch(() => undefined);
  await exchange(socket, pending, {
    status: "failure",
    error: { code: "bad_request", message: "version is not the offered one" },
  }).catch(() => undefined);
  await expect(pending).rejects.toThrow("version is not the offered one");
  client.dispose();
});

test("onUpdateStateChanged passes the status of update_state_changed events only", async () => {
  const { client, socket } = await openedClient();
  const seen: UpdateStatus[] = [];
  const stop = onUpdateStateChanged(client, (status) => seen.push(status));
  socket.simulateMessage(
    JSON.stringify({ type: "event", event: { type: "update_state_changed", ...STATUS } }),
  );
  socket.simulateMessage(JSON.stringify({ type: "event", event: { type: "notice_raised" } }));
  await wait(5);
  expect(seen).toEqual([STATUS]);
  stop();
  socket.simulateMessage(
    JSON.stringify({ type: "event", event: { type: "update_state_changed", ...STATUS } }),
  );
  await wait(5);
  expect(seen.length).toBe(1);
  client.dispose();
});

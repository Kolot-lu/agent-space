import { expect, test } from "nsh/test";
import type { Event, InstallProgress, Outcome, ProviderSetupStatus } from "../generated";
import { exchange, openedClient } from "./fake-client";
import {
  onProviderInstallProgress,
  onProviderStateChanged,
  providerCancelInstall,
  providerClearApiKey,
  providerInstall,
  providerRemove,
  providerSetApiKey,
  providerSignIn,
  providerSignInCancel,
  providerSignInReopen,
  providerSignOut,
  providerSignOutEverywhere,
  providerStatus,
  providerStatuses,
  providerUpdate,
  providerUseBinary,
} from "./providers";

const READY: ProviderSetupStatus = {
  provider: "claude",
  state: "ready",
  found: [],
  account: { email: "a@example.com", plan: "Max" },
};

function statusOk(status: ProviderSetupStatus = READY): Outcome {
  return { status: "success", output: { type: "provider_status", status } };
}

function wait(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

test("providerStatuses requests the list and unwraps statuses", async () => {
  const { client, socket } = await openedClient();
  const pending = providerStatuses(client);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "provider_statuses", statuses: [READY] },
  });
  expect(command).toEqual({ type: "provider_statuses" });
  await expect(pending).resolves.toEqual([READY]);
  client.dispose();
});

test("providerStatus sends the provider id", async () => {
  const { client, socket } = await openedClient();
  const pending = providerStatus(client, "cursor");
  const command = await exchange(socket, pending, statusOk({ ...READY, provider: "cursor" }));
  expect(command).toEqual({ type: "provider_status", provider: "cursor" });
  client.dispose();
});

test("providerUseBinary sends path", async () => {
  const { client, socket } = await openedClient();
  const pending = providerUseBinary(client, "claude", "/usr/local/bin/claude");
  const command = await exchange(socket, pending, statusOk());
  expect(command).toEqual({
    type: "provider_use_binary",
    provider: "claude",
    path: "/usr/local/bin/claude",
  });
  client.dispose();
});

test("providerSetApiKey and providerClearApiKey send the right commands", async () => {
  const { client, socket } = await openedClient();
  const setPending = providerSetApiKey(client, "claude", "sk-test");
  expect(await exchange(socket, setPending, statusOk())).toEqual({
    type: "provider_set_api_key",
    provider: "claude",
    key: "sk-test",
  });
  const clearPending = providerClearApiKey(client, "claude");
  expect(await exchange(socket, clearPending, statusOk())).toEqual({
    type: "provider_clear_api_key",
    provider: "claude",
  });
  client.dispose();
});

test("install, cancel, update, remove wrappers send commands", async () => {
  const { client, socket } = await openedClient();
  expect(await exchange(socket, providerInstall(client, "cursor"), statusOk())).toEqual({
    type: "provider_install",
    provider: "cursor",
  });
  expect(await exchange(socket, providerCancelInstall(client, "cursor"), statusOk())).toEqual({
    type: "provider_cancel_install",
    provider: "cursor",
  });
  expect(await exchange(socket, providerUpdate(client, "cursor"), statusOk())).toEqual({
    type: "provider_update",
    provider: "cursor",
  });
  expect(await exchange(socket, providerRemove(client, "cursor"), statusOk())).toEqual({
    type: "provider_remove",
    provider: "cursor",
  });
  client.dispose();
});

test("sign-in wrappers send commands", async () => {
  const { client, socket } = await openedClient();
  expect(await exchange(socket, providerSignIn(client, "claude"), statusOk())).toEqual({
    type: "provider_sign_in",
    provider: "claude",
  });
  expect(await exchange(socket, providerSignInReopen(client, "claude"), statusOk())).toEqual({
    type: "provider_sign_in_reopen",
    provider: "claude",
  });
  expect(await exchange(socket, providerSignInCancel(client, "claude"), statusOk())).toEqual({
    type: "provider_sign_in_cancel",
    provider: "claude",
  });
  expect(await exchange(socket, providerSignOut(client, "claude"), statusOk())).toEqual({
    type: "provider_sign_out",
    provider: "claude",
  });
  expect(await exchange(socket, providerSignOutEverywhere(client, "claude"), statusOk())).toEqual({
    type: "provider_sign_out_everywhere",
    provider: "claude",
  });
  client.dispose();
});

test("onProviderStateChanged delivers status snapshots", async () => {
  const { client, socket } = await openedClient();
  const seen: ProviderSetupStatus[] = [];
  const stop = onProviderStateChanged(client, (status) => {
    seen.push(status);
  });
  const event: Event = { type: "provider_state_changed", status: READY };
  socket.simulateMessage(JSON.stringify({ type: "event", event }));
  await wait(10);
  expect(seen).toEqual([READY]);
  stop();
  client.dispose();
});

test("onProviderInstallProgress delivers progress samples", async () => {
  const { client, socket } = await openedClient();
  const seen: Array<{ provider: string; progress: InstallProgress }> = [];
  const stop = onProviderInstallProgress(client, (provider, progress) => {
    seen.push({ provider, progress });
  });
  const progress: InstallProgress = {
    step: "download",
    done_bytes: 42,
    total_bytes: 100,
  };
  const event: Event = {
    type: "provider_install_progress",
    provider: "cursor",
    progress,
  };
  socket.simulateMessage(JSON.stringify({ type: "event", event }));
  await wait(10);
  expect(seen).toEqual([{ provider: "cursor", progress }]);
  stop();
  client.dispose();
});

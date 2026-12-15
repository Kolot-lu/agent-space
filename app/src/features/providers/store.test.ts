import { expect, test } from "nsh/test";
import type { Event, InstallProgress, ProviderSetupStatus } from "../../generated";
import { openedClient } from "../../api/fake-client";
import { SAMPLE_SETUP_STATUSES } from "./samples";
import { createProviderSetupStore } from "./store";

function wait(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

test("store applies provider_state_changed and install progress events", async () => {
  const { client, socket } = await openedClient();
  const store = createProviderSetupStore();
  store.seed([SAMPLE_SETUP_STATUSES.not_installed!]);
  store.detach();
  // Re-attach without clearing seed: call attach path via load's subscriptions only.
  const statuses: ProviderSetupStatus[] = [
    { provider: "cursor", state: "not_installed", found: [] },
  ];
  store.seed(statuses);

  // Manually wire the same handlers load() would (without refetch).
  const unsubState = client.subscribe((event: Event) => {
    if (event.type === "provider_state_changed") {
      store.upsertStatus(event.status);
    }
  });
  const unsubProgress = client.subscribe((event: Event) => {
    if (event.type === "provider_install_progress") {
      store.applyInstallProgress(event.provider, event.progress);
    }
  });

  const progress: InstallProgress = {
    step: "download",
    done_bytes: 40,
    total_bytes: 100,
  };
  socket.simulateMessage(
    JSON.stringify({
      type: "event",
      event: {
        type: "provider_install_progress",
        provider: "cursor",
        progress,
      } satisfies Event,
    }),
  );
  await wait(10);
  expect(store.statusOf("cursor")?.state).toBe("installing");
  expect(store.statusOf("cursor")?.install).toEqual(progress);

  const ready: ProviderSetupStatus = {
    provider: "cursor",
    state: "ready",
    found: [],
    account: { email: "a@b.c", plan: "Pro" },
  };
  socket.simulateMessage(
    JSON.stringify({
      type: "event",
      event: { type: "provider_state_changed", status: ready } satisfies Event,
    }),
  );
  await wait(10);
  expect(store.statusOf("cursor")?.state).toBe("ready");

  unsubState();
  unsubProgress();
  client.dispose();
});

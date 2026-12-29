import { expect, test } from "nsh/test";
import type { Event, InstallProgress, ProviderSetupStatus } from "../../generated";
import { openedClient } from "../../api/fake-client";
import { SAMPLE_SETUP_STATUSES } from "./samples";
import { storeCardActions } from "./provider-lists";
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

type Sent = { type: string; provider?: string };

/** Client stub that records commands and answers every one with a `provider_status`. */
function recordingClient(statuses: ProviderSetupStatus[], sent: Sent[]) {
  return {
    subscribe: () => () => undefined,
    request: async (command: Sent) => {
      sent.push(command);
      if (command.type === "list_models") {
        return {
          status: "success",
          output: {
            type: "models",
            models: [
              { id: "sonnet", display_name: "Sonnet", reasoning_efforts: [] },
              { id: "opus[fast=true]", reasoning_efforts: [] },
              { id: "opus[fast=false]", reasoning_efforts: [] },
            ],
          },
        };
      }
      if (command.type === "provider_statuses") {
        return { status: "success", output: { type: "provider_statuses", statuses } };
      }
      return {
        status: "success",
        output: {
          type: "provider_status",
          status: statuses.find((row) => row.provider === command.provider)!,
        },
      };
    },
  } as unknown as Parameters<ReturnType<typeof createProviderSetupStore>["load"]>[0];
}

/** Loads a recording client with `statuses`, runs `run`, returns the commands after the load. */
async function commandsOf(
  statuses: ProviderSetupStatus[],
  run: (store: ReturnType<typeof createProviderSetupStore>) => Promise<unknown>,
): Promise<Sent[]> {
  const sent: Sent[] = [];
  const store = createProviderSetupStore();
  await store.load(recordingClient(statuses, sent));
  await run(store);
  return sent.slice(1).filter((command) => command.type !== "list_models");
}

const types = (sent: Sent[]): string[] => sent.map((c) => c.type);

test("reinstall removes the app copy, then installs again", async () => {
  const sent = await commandsOf([SAMPLE_SETUP_STATUSES.ready!], (s) => s.reinstall("claude"));
  expect(types(sent)).toEqual(["provider_remove", "provider_install"]);
});

test("switch account signs out everywhere, then starts a new sign-in", async () => {
  const sent = await commandsOf([SAMPLE_SETUP_STATUSES.ready!], (s) => s.switchAccount("claude"));
  expect(types(sent)).toEqual(["provider_sign_out_everywhere", "provider_sign_in"]);
});

test("sign out forgets an API key", async () => {
  const keyed: ProviderSetupStatus = { ...SAMPLE_SETUP_STATUSES.ready!, auth: "api_key" };
  const sent = await commandsOf([keyed], (s) => s.signOut("claude"));
  expect(types(sent)).toEqual(["provider_sign_out"]);
});

test("sign out of a subscription runs the CLI logout", async () => {
  const sent = await commandsOf([SAMPLE_SETUP_STATUSES.ready!], (s) => s.signOut("claude"));
  expect(types(sent)).toEqual(["provider_sign_out_everywhere"]);
});

test("update and remove send their commands", async () => {
  const sent = await commandsOf([SAMPLE_SETUP_STATUSES.ready!], async (s) => {
    await s.update("claude");
    await s.remove("claude");
  });
  expect(types(sent)).toEqual(["provider_update", "provider_remove"]);
});

test("a ready provider lists its models, a provider that is not ready does not ask", async () => {
  const sent: Sent[] = [];
  const store = createProviderSetupStore();
  await store.load(
    recordingClient([SAMPLE_SETUP_STATUSES.ready!, SAMPLE_SETUP_STATUSES.not_installed!], sent),
  );
  await wait(10);
  expect(store.modelsOf(SAMPLE_SETUP_STATUSES.ready!.provider)).toEqual(["Sonnet", "opus"]);
  expect(store.modelsOf(SAMPLE_SETUP_STATUSES.not_installed!.provider)).toEqual([]);
  expect(sent.filter((command) => command.type === "list_models").length).toBe(1);
});

/** Like [`recordingClient`], but `update` is answered with `reply` and events can be pushed. */
function updatingClient(reply: ProviderSetupStatus, listed: ProviderSetupStatus) {
  const listeners: Array<(event: Event) => void> = [];
  const client = {
    subscribe: (listener: (event: Event) => void) => {
      listeners.push(listener);
      return () => undefined;
    },
    request: async (command: Sent) => {
      if (command.type === "provider_statuses") {
        return { status: "success", output: { type: "provider_statuses", statuses: [listed] } };
      }
      if (command.type === "list_models") {
        return { status: "success", output: { type: "models", models: [] } };
      }
      return { status: "success", output: { type: "provider_status", status: reply } };
    },
  } as unknown as Parameters<ReturnType<typeof createProviderSetupStore>["load"]>[0];
  const push = (status: ProviderSetupStatus): void =>
    listeners.forEach((listener) =>
      listener({ type: "provider_state_changed", status } as Event),
    );
  return { client, push };
}

const READY = SAMPLE_SETUP_STATUSES.ready!;

test("an update that finds nothing newer says the current version is the latest", async () => {
  const { client } = updatingClient(READY, READY);
  const store = createProviderSetupStore();
  await store.load(client);
  await store.update("claude");
  expect(store.updateNotice()["claude"]).toEqual({ kind: "latest", version: "2.1.4" });
});

test("an update that downloads says the new version once it is in", async () => {
  const installing: ProviderSetupStatus = { ...READY, state: "installing" };
  const { client, push } = updatingClient(installing, READY);
  const store = createProviderSetupStore();
  await store.load(client);
  await store.update("claude");
  expect(store.updateNotice()["claude"]).toBeUndefined();
  push({ ...READY, version: "2.2.0" });
  expect(store.updateNotice()["claude"]).toEqual({ kind: "updated", version: "2.2.0" });
});

test("an update that fails leaves the problem to speak and no note", async () => {
  const installing: ProviderSetupStatus = { ...READY, state: "installing" };
  const { client, push } = updatingClient(installing, READY);
  const store = createProviderSetupStore();
  await store.load(client);
  await store.update("claude");
  push({ ...READY, state: "problem" });
  expect(store.updateNotice()["claude"]).toBeUndefined();
});

test("the next action clears the note", async () => {
  const { client } = updatingClient(READY, READY);
  const store = createProviderSetupStore();
  await store.load(client);
  await store.update("claude");
  await store.remove("claude");
  expect(store.updateNotice()["claude"]).toBeUndefined();
});

test("the problem card's repair actions run the same store calls on every page", async () => {
  for (const id of ["claude", "cursor"]) {
    const problem: ProviderSetupStatus = {
      provider: id,
      state: "problem",
      found: [],
      problem: { message: "The program is missing", fix: "reinstall" },
    };
    for (const [action, expected] of [
      ["onReinstall", ["provider_remove", "provider_install"]],
      ["onRemove", ["provider_remove"]],
      ["onUpdate", ["provider_update"]],
    ] as const) {
      const sent = await commandsOf([problem], async (store) => {
        storeCardActions(store, id, () => undefined).repair[action]();
        await new Promise((resolve) => setTimeout(resolve, 20));
      });
      expect([id, action, types(sent)]).toEqual([id, action, expected]);
    }
  }
});

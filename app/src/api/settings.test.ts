import { expect, test } from "nsh/test";
import type { Command, ModelSettings, Outcome } from "../generated";
import { createDaemonClient, type DaemonClient } from "./client";
import { PROTOCOL_VERSION } from "./constants";
import { DaemonError } from "./errors";
import { FakeWebSocket } from "./fake-socket";
import {
  getModelSettings,
  listModels,
  listProviders,
  resolveModel,
  setGlobalModels,
  setProjectModels,
  setRoleModel,
} from "./settings";

const PROJECT = "11111111-1111-4111-8111-111111111111";

const SETTINGS: ModelSettings = {
  global: {
    coordinator: { provider: "claude", model: "opus", reasoning_effort: "high" },
    worker: { provider: "claude", model: "sonnet" },
  },
  roles: [],
};

function wait(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function openedClient(): Promise<{ client: DaemonClient; socket: FakeWebSocket }> {
  const socket = new FakeWebSocket({ autoOpen: true });
  const client = createDaemonClient({
    token: "secret",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });
  client.start();
  await wait(20);
  socket.simulateMessage(
    JSON.stringify({
      type: "welcome",
      protocol_version: PROTOCOL_VERSION,
      daemon_version: "0.0.0-test",
    }),
  );
  await wait(10);
  return { client, socket };
}

async function exchange(
  socket: FakeWebSocket,
  pending: Promise<unknown>,
  output: Outcome,
): Promise<Command> {
  await wait(10);
  const request = JSON.parse(socket.sent[socket.sent.length - 1]!) as {
    type: string;
    id: number;
    command: Command;
  };
  expect(request.type).toBe("request");
  socket.simulateMessage(
    JSON.stringify({ type: "response", id: request.id, outcome: output }),
  );
  await pending;
  return request.command;
}

function saved(settings: ModelSettings = SETTINGS): Outcome {
  return { status: "success", output: { type: "model_settings", settings } };
}

test("listProviders requests the catalog and unwraps providers", async () => {
  const { client, socket } = await openedClient();
  const pending = listProviders(client);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "providers", providers: [{ id: "claude", supports_mcp: true }] },
  });
  expect(command).toEqual({ type: "list_providers" });
  await expect(pending).resolves.toEqual([{ id: "claude", supports_mcp: true }]);
  client.dispose();
});

test("listModels sends the provider and unwraps models", async () => {
  const { client, socket } = await openedClient();
  const pending = listModels(client, "claude");
  const command = await exchange(socket, pending, {
    status: "success",
    output: {
      type: "models",
      provider: "claude",
      models: [{ id: "opus", reasoning_efforts: ["high"] }],
    },
  });
  expect(command).toEqual({ type: "list_models", provider: "claude" });
  await expect(pending).resolves.toEqual([{ id: "opus", reasoning_efforts: ["high"] }]);
  client.dispose();
});

test("getModelSettings omits project when null and unwraps settings", async () => {
  const { client, socket } = await openedClient();
  const pending = getModelSettings(client, null);
  const command = await exchange(socket, pending, saved());
  expect(command).toEqual({ type: "get_model_settings" });
  await expect(pending).resolves.toEqual(SETTINGS);
  client.dispose();
});

test("getModelSettings includes the project when set", async () => {
  const { client, socket } = await openedClient();
  const pending = getModelSettings(client, PROJECT);
  const command = await exchange(socket, pending, saved());
  expect(command).toEqual({ type: "get_model_settings", project: PROJECT });
  client.dispose();
});

test("setGlobalModels sends defaults and returns fresh settings", async () => {
  const { client, socket } = await openedClient();
  const defaults = SETTINGS.global;
  const pending = setGlobalModels(client, defaults);
  const command = await exchange(socket, pending, saved());
  expect(command).toEqual({ type: "set_global_models", defaults });
  await expect(pending).resolves.toEqual(SETTINGS);
  client.dispose();
});

test("setGlobalModels surfaces a daemon validation error", async () => {
  const { client, socket } = await openedClient();
  const pending = setGlobalModels(client, SETTINGS.global);
  await exchange(socket, pending.catch(() => undefined), {
    status: "failure",
    error: { code: "bad_request", message: "model is not available" },
  });
  try {
    await pending;
    expect(false).toBe(true);
  } catch (err) {
    expect(err instanceof DaemonError).toBe(true);
    expect((err as DaemonError).message).toBe("model is not available");
  }
  client.dispose();
});

test("setProjectModels omits defaults when clearing", async () => {
  const { client, socket } = await openedClient();
  const pending = setProjectModels(client, PROJECT, null);
  const command = await exchange(socket, pending, saved());
  expect(command).toEqual({ type: "set_project_models", project: PROJECT });
  await expect(pending).resolves.toEqual(SETTINGS);
  client.dispose();
});

test("setProjectModels sends defaults when overriding", async () => {
  const { client, socket } = await openedClient();
  const pending = setProjectModels(client, PROJECT, SETTINGS.global);
  const command = await exchange(
    socket,
    pending,
    saved({ ...SETTINGS, project: SETTINGS.global }),
  );
  expect(command).toEqual({
    type: "set_project_models",
    project: PROJECT,
    defaults: SETTINGS.global,
  });
  client.dispose();
});

test("setRoleModel omits model when removing a role", async () => {
  const { client, socket } = await openedClient();
  const pending = setRoleModel(client, PROJECT, "backend", null);
  const command = await exchange(socket, pending, saved());
  expect(command).toEqual({ type: "set_role_model", project: PROJECT, role: "backend" });
  client.dispose();
});

test("setRoleModel sends the override and unwraps settings", async () => {
  const { client, socket } = await openedClient();
  const model = { provider: "cursor", model: "gpt-5" };
  const next: ModelSettings = {
    ...SETTINGS,
    roles: [{ role: "backend", model }],
  };
  const pending = setRoleModel(client, PROJECT, "backend", model);
  const command = await exchange(socket, pending, saved(next));
  expect(command).toEqual({
    type: "set_role_model",
    project: PROJECT,
    role: "backend",
    model,
  });
  await expect(pending).resolves.toEqual(next);
  client.dispose();
});

test("resolveModel sends project, role and kind and unwraps the model", async () => {
  const { client, socket } = await openedClient();
  const model = { provider: "claude", model: "opus", reasoning_effort: "high" };
  const pending = resolveModel(client, PROJECT, "coordinator", "coordinator");
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "model", model },
  });
  expect(command).toEqual({
    type: "resolve_model",
    project: PROJECT,
    role: "coordinator",
    kind: "coordinator",
  });
  await expect(pending).resolves.toEqual(model);
  client.dispose();
});

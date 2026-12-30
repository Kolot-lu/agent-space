import { expect, test } from "nsh/test";
import { signal } from "nsh";
import type { ProjectIconCache } from "../api";
import { sampleRun, sampleSnapshot, createCommandsStore } from "../features/commands";
import { createGitSetupStore, createProviderSetupStore } from "../features/providers";
import { createSessionsStore } from "../features/sessions";
import type { CommandOutput, Command } from "../generated";
import { createAccountUsageSession } from "./account-usage-session";
import { createClientBinding } from "./client-binding";
import { createDeviceIconCaches } from "./device-icon-caches";
import { createFakeDevice } from "./devices/fake-device";
import { createLimitsSession } from "./limits-session";
import { createUsageSession } from "./usage-session";

const pause = () => new Promise((resolve) => setTimeout(resolve, 40));

function answer(command: Command): CommandOutput {
  switch (command.type) {
    case "list_commands":
      return { type: "commands", commands: [] };
    case "get_system_load":
      return { type: "system_load", snapshot: sampleSnapshot({ ram: 62, cpu: 7, heavy: 2, queued: 0 }) };
    case "get_session_slots":
      return { type: "session_slots", slots: { live: 1, cap: 4, queued: [], kept_awake: [], asleep_with_limit: [], asleep: 0 } };
    default:
      return { type: "done" };
  }
}

test("another device shows none of the last one's figures until it answers", async () => {
  const local = createFakeDevice({ answer });
  const remote = createFakeDevice({ device: "vps", answer });
  local.client.start();
  remote.client.start();
  await pause();
  local.welcome();
  await pause();

  const commands = createCommandsStore();
  const sessions = createSessionsStore();
  const binding = createClientBinding({
    iconCache: signal<ProjectIconCache | null>(null),
    icons: createDeviceIconCaches({ deviceOf: () => "vps", clientOf: () => null }),
    providerSetup: createProviderSetupStore(),
    gitSetup: createGitSetupStore(),
    commands,
    sessions,
    limits: createLimitsSession(),
    accountUsage: createAccountUsageSession(),
    usage: createUsageSession(),
    onEvent: () => undefined,
  });
  binding.bind(local.client);
  await pause();
  expect(commands.load()?.ram_used_percent).toBe(62);
  expect(sessions.slots()?.live).toBe(1);

  // the other device's link is down: nothing answers
  binding.bind(remote.client);
  await pause();
  expect(commands.load()).toBe(null);
  expect(commands.runs()).toBe(null);
  expect(sessions.slots()).toBe(null);

  // it connects: its own figures are read without binding again
  remote.welcome();
  await pause();
  expect(commands.load()?.ram_used_percent).toBe(62);
  expect(sessions.slots()?.live).toBe(1);
  local.client.dispose();
  remote.client.dispose();
});

test("a resync event reads every figure kept from events again", async () => {
  const running = sampleRun({
    id: "r1",
    argv: ["python3", "-m", "http.server"],
    class: "server",
    status: { type: "running", pid: 7 },
    queuedAgo: 5_000,
    startedAgo: 4_000,
  });
  let truth: CommandOutput = { type: "commands", commands: [running] };
  const device = createFakeDevice({
    answer: (command) => (command.type === "list_commands" ? truth : answer(command)),
  });
  device.client.start();
  await pause();
  device.welcome();
  await pause();
  const commands = createCommandsStore();
  const binding = createClientBinding({
    iconCache: signal<ProjectIconCache | null>(null),
    icons: createDeviceIconCaches({ deviceOf: () => "vps", clientOf: () => null }),
    providerSetup: createProviderSetupStore(),
    gitSetup: createGitSetupStore(),
    commands,
    sessions: createSessionsStore(),
    limits: createLimitsSession(),
    accountUsage: createAccountUsageSession(),
    usage: createUsageSession(),
    onEvent: () => undefined,
  });
  binding.bind(device.client);
  await pause();
  expect(commands.groups().running.map((run) => run.id)).toEqual(["r1"]);

  // The run ended while the daemon was dropping events for this connection.
  truth = { type: "commands", commands: [{ ...running, status: { type: "exited", code: 0 } }] };
  device.push({ type: "resync", missed: 12 });
  await pause();

  expect(commands.groups().running).toEqual([]);
  expect(commands.groups().finished.map((run) => run.id)).toEqual(["r1"]);
  device.client.dispose();
});

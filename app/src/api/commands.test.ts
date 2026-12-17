import { expect, test } from "nsh/test";
import {
  cancelCommand,
  getCommandOutput,
  getSystemLoad,
  killCommand,
  listCommands,
  moveCommandToFront,
  onCommandSaved,
  onSystemLoad,
  setCommandLimits,
} from "./commands";
import { exchange, openedClient } from "./fake-client";

const RUN = {
  id: "cmd-1",
  project: "proj-1",
  origin: "run_command" as const,
  argv: ["cargo", "test"],
  cwd: "/tmp",
  class: "test" as const,
  wait: "notify" as const,
  status: { type: "running" as const },
  queued_at: 1,
  started_at: 2,
};

test("listCommands requests include_finished and returns runs", async () => {
  const { client, socket } = await openedClient();
  const pending = listCommands(client, { includeFinished: true });
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "commands", commands: [RUN] },
  });
  expect(command).toEqual({
    type: "list_commands",
    include_finished: true,
  });
  await expect(pending).resolves.toEqual([RUN]);
  client.dispose();
});

test("getCommandOutput / kill / cancel / move / limits / load", async () => {
  const { client, socket } = await openedClient();

  const outputPending = getCommandOutput(client, "cmd-1", 50);
  expect(
    await exchange(socket, outputPending, {
      status: "success",
      output: { type: "command_lines", lines: ["ok"] },
    }),
  ).toEqual({ type: "get_command_output", id: "cmd-1", tail: 50 });
  await expect(outputPending).resolves.toEqual(["ok"]);

  const killPending = killCommand(client, "cmd-1", "stuck");
  expect(
    await exchange(socket, killPending, {
      status: "success",
      output: {
        type: "command_run",
        run: {
          ...RUN,
          status: { type: "killed", by: { type: "user" }, reason: "stuck" },
        },
      },
    }),
  ).toEqual({ type: "kill_command", id: "cmd-1", reason: "stuck" });
  await killPending;

  const cancelPending = cancelCommand(client, "cmd-1");
  expect(
    await exchange(socket, cancelPending, {
      status: "success",
      output: {
        type: "command_run",
        run: { ...RUN, status: { type: "cancelled", by: { type: "user" } } },
      },
    }),
  ).toEqual({ type: "cancel_command", id: "cmd-1" });
  await cancelPending;

  const movePending = moveCommandToFront(client, "cmd-1");
  expect(
    await exchange(socket, movePending, {
      status: "success",
      output: { type: "done" },
    }),
  ).toEqual({ type: "move_command_to_front", id: "cmd-1" });
  await movePending;

  const limits = {
    heavy_cap: 1,
    min_ram_available_percent: 15,
    max_cpu_percent: 90,
    act_ram_percent: 95,
    memory_policy: "ask" as const,
  };
  const snapshot = {
    load: {
      ram_used_percent: 40,
      ram_total_bytes: 32,
      ram_available_bytes: 20,
      swap_used_percent: 0,
      cpu_percent: 10,
      sampled_at: 1,
    },
    running_heavy: 0,
    limits,
    queued: 0,
  };
  const setPending = setCommandLimits(client, limits);
  expect(
    await exchange(socket, setPending, {
      status: "success",
      output: { type: "system_load", snapshot },
    }),
  ).toEqual({ type: "set_command_limits", limits });
  await expect(setPending).resolves.toEqual(snapshot);

  const loadPending = getSystemLoad(client);
  expect(
    await exchange(socket, loadPending, {
      status: "success",
      output: { type: "system_load", snapshot },
    }),
  ).toEqual({ type: "get_system_load" });
  await expect(loadPending).resolves.toEqual(snapshot);

  client.dispose();
});

test("event helpers forward command_saved and system_load", async () => {
  const { client, socket } = await openedClient();
  const saved: unknown[] = [];
  const loads: unknown[] = [];
  const offSaved = onCommandSaved(client, (run) => saved.push(run));
  const offLoad = onSystemLoad(client, (snap) => loads.push(snap));
  socket.simulateMessage(
    JSON.stringify({ type: "event", event: { type: "command_saved", run: RUN } }),
  );
  socket.simulateMessage(
    JSON.stringify({
      type: "event",
      event: {
        type: "system_load",
        load: {
          ram_used_percent: 10,
          ram_total_bytes: 1,
          ram_available_bytes: 1,
          swap_used_percent: 0,
          cpu_percent: 1,
          sampled_at: 1,
        },
        running_heavy: 1,
        limits: {
          heavy_cap: 2,
          min_ram_available_percent: 15,
          max_cpu_percent: 90,
          act_ram_percent: 95,
          memory_policy: "ask",
        },
      },
    }),
  );
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(saved).toEqual([RUN]);
  expect(loads).toHaveLength(1);
  offSaved();
  offLoad();
  client.dispose();
});

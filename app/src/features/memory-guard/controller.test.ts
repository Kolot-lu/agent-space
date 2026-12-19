import { expect, test } from "nsh/test";
import type { CommandLimits, CommandRun } from "../../generated";
import { exchange, openedClient } from "../../api/fake-client";
import { createMemoryGuardController } from "./controller";
import { SNOOZE_MS, deriveGuardView } from "./state";
import {
  GUARD_LIMITS,
  bindGuard,
  guardHeavy,
  guardLoad,
} from "./test-fixtures";
import type { MemoryGuardController } from "./controller";

function openAsk(
  now: () => number = () => 1_000,
): { guard: MemoryGuardController; runs: CommandRun[] } {
  const guard = bindGuard(now);
  const runs = [guardHeavy("a", 10)];
  syncRam(guard, 96, runs);
  return { guard, runs };
}

function syncRam(
  guard: MemoryGuardController,
  ram: number,
  runs: readonly CommandRun[] = [guardHeavy("a", 10)],
  limits: CommandLimits = GUARD_LIMITS,
): void {
  guard.sync({ load: guardLoad(ram), limits, runs: [...runs] });
}

test("banner shows at warn, hides after dismiss, returns after re-arm", () => {
  const guard = bindGuard();
  syncRam(guard, 87);
  expect(guard.showBanner()).toBe(true);
  guard.dismissBanner();
  expect(guard.showBanner()).toBe(false);
  syncRam(guard, 87);
  expect(guard.showBanner()).toBe(false);
  syncRam(guard, 80);
  expect(guard.showBanner()).toBe(false);
  syncRam(guard, 86);
  expect(guard.showBanner()).toBe(true);
});

test("ask dialog opens at act with Ask, not Warn/Auto, not while snoozed", () => {
  const guard = bindGuard(() => 1_000);
  const runs = [guardHeavy("new", 30, 100), guardHeavy("old", 10, 200)];
  syncRam(guard, 96, runs, { ...GUARD_LIMITS, memory_policy: "warn" });
  expect(guard.dialogOpen()).toBe(false);
  syncRam(guard, 96, runs, { ...GUARD_LIMITS, memory_policy: "auto" });
  expect(guard.dialogOpen()).toBe(false);
  syncRam(guard, 96, runs);
  expect(guard.dialogOpen()).toBe(true);
  expect([...guard.selected()]).toEqual(["new"]);
  guard.snooze();
  expect(guard.dialogOpen()).toBe(false);
  syncRam(guard, 96, runs);
  expect(guard.dialogOpen()).toBe(false);
});

test("snooze expires after 10 min at act and reopens the ask dialog", () => {
  let now = 1_000;
  const { guard, runs } = openAsk(() => now);
  expect(guard.dialogOpen()).toBe(true);
  guard.snooze();
  expect(guard.dialogOpen()).toBe(false);
  now += SNOOZE_MS + 1;
  syncRam(guard, 96, runs);
  expect(guard.dialogOpen()).toBe(true);
});

test("dropping below act during snooze clears it and reopens on the next climb", () => {
  const { guard, runs } = openAsk();
  expect(guard.dialogOpen()).toBe(true);
  guard.snooze();
  expect(guard.dialogOpen()).toBe(false);
  syncRam(guard, 90, runs);
  expect(guard.dialogOpen()).toBe(false);
  syncRam(guard, 96, runs);
  expect(guard.dialogOpen()).toBe(true);
});

test("kill selected calls kill_command with reason memory", async () => {
  const { client, socket } = await openedClient();
  const guard = createMemoryGuardController({
    getClient: () => client,
    getProjects: () => [],
    getAgents: () => [],
    onOpenResources: () => undefined,
  });
  const runs = [guardHeavy("cmd-1", 20)];
  syncRam(guard, 96, runs);
  expect(guard.dialogOpen()).toBe(true);
  const pending = guard.killSelected();
  expect(
    await exchange(socket, pending, {
      status: "success",
      output: {
        type: "command_run",
        run: {
          ...runs[0]!,
          status: {
            type: "killed",
            by: { type: "user" },
            reason: "memory",
          },
        },
      },
    }),
  ).toEqual({ type: "kill_command", id: "cmd-1", reason: "memory" });
  await pending;
  expect(guard.dialogOpen()).toBe(false);
  client.dispose();
});

test("deriveGuardView edges match contract thresholds", () => {
  expect(deriveGuardView(null, GUARD_LIMITS, null).level).toBe("ok");
  expect(deriveGuardView(guardLoad(84), GUARD_LIMITS, []).level).toBe("ok");
  expect(deriveGuardView(guardLoad(85), GUARD_LIMITS, []).level).toBe("warn");
  expect(deriveGuardView(guardLoad(95), GUARD_LIMITS, []).level).toBe("act");
});

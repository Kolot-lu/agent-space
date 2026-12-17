import { sampleRun } from "../src/features/commands";
import type { CommandLimits, CommandRun } from "../src/generated";

export const MEMORY_GUARD_LIMITS: CommandLimits = {
  heavy_cap: 2,
  min_ram_available_percent: 15,
  max_cpu_percent: 90,
  act_ram_percent: 95,
  memory_policy: "ask",
};

/** Three heavy running commands for the Ask dialog screenshot. */
export function memoryGuardAskRows(): CommandRun[] {
  return [
    sampleRun({
      id: "cmd-e2e",
      agent: "agent-frontend",
      argv: ["pnpm", "test:e2e"],
      class: "e2e",
      status: { type: "running", pid: 1 },
      queuedAgo: 200_000,
      startedAgo: 190_000,
      peakRss: 2.1 * 1024 ** 3,
    }),
    sampleRun({
      id: "cmd-build",
      agent: "agent-frontend",
      project: "proj-docs",
      argv: ["next", "build"],
      class: "build",
      status: { type: "running", pid: 2 },
      queuedAgo: 180_000,
      startedAgo: 170_000,
      peakRss: 1.3 * 1024 ** 3,
    }),
    sampleRun({
      id: "cmd-test",
      agent: "agent-backend",
      argv: ["cargo", "test", "-p", "orders"],
      class: "test",
      status: { type: "running", pid: 3 },
      queuedAgo: 160_000,
      startedAgo: 150_000,
      peakRss: 410 * 1024 ** 2,
    }),
  ];
}

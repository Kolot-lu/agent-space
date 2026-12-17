import type { CommandLimits, CommandRun, SystemLoad } from "../../generated";
import {
  createMemoryGuardController,
  type MemoryGuardController,
} from "./controller";

export const GUARD_LIMITS: CommandLimits = {
  heavy_cap: 2,
  min_ram_available_percent: 15,
  max_cpu_percent: 90,
  act_ram_percent: 95,
  memory_policy: "ask",
};

/** System load sample for guard unit tests. */
export function guardLoad(ram: number): SystemLoad {
  const total = 64 * 1024 ** 3;
  return {
    ram_used_percent: ram,
    ram_total_bytes: total,
    ram_available_bytes: Math.round(total * (1 - ram / 100)),
    swap_used_percent: 0,
    cpu_percent: 40,
    sampled_at: 1,
  };
}

/** Running heavy command for guard unit tests. */
export function guardHeavy(
  id: string,
  startedAt: number,
  peakRss?: number,
): CommandRun {
  return {
    id,
    project: "proj",
    agent: "agent",
    origin: "run_command",
    argv: ["cargo", "test", id],
    cwd: "/tmp",
    class: "test",
    wait: "notify",
    status: { type: "running", pid: 1 },
    queued_at: startedAt - 1,
    started_at: startedAt,
    peak_rss_bytes: peakRss,
  };
}

/** Controller with no daemon, optional clock. */
export function bindGuard(now?: () => number): MemoryGuardController {
  return createMemoryGuardController({
    getClient: () => null,
    getProjects: () => [],
    getAgents: () => [],
    onOpenResources: () => undefined,
    now,
  });
}

import type { CommandLimits, ResourceView } from "../src/generated";

const DEFAULT_LIMITS: CommandLimits = {
  heavy_cap: 2,
  min_ram_available_percent: 15,
  max_cpu_percent: 75,
  act_ram_percent: 92,
  memory_policy: "ask",
};

/** Compact resource view for harnesses that only need `get_resources` to succeed. */
export function defaultResourceView(
  limits: CommandLimits = DEFAULT_LIMITS,
  limitsMode: ResourceView["limits_mode"] = "auto",
): ResourceView {
  return {
    facts: {
      logical_cpus: 10,
      ram_total_bytes: 32 * 1024 * 1024 * 1024,
      on_battery: false,
      has_battery: true,
      desktop_session: true,
    },
    detected: "personal",
    budget: {
      profile: "personal",
      source: "detected",
      heavy_cap: limits.heavy_cap,
      background_threads: 4,
      reserve_cpu_percent: 25,
      reserve_ram_percent: 15,
    },
    limits_mode: limitsMode,
    limits,
    auto_limits: limitsMode === "auto" ? limits : DEFAULT_LIMITS,
    background: { state: "run", threads: 4 },
    fast_indexing: true,
    index_pace: "throttled",
  };
}

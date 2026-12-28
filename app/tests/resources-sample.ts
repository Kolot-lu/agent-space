import type {
  CommandLimits,
  DeviceProfile,
  PauseReason,
  ResourceView,
} from "../src/generated";

const GB = 1024 * 1024 * 1024;

const PERSONAL_AUTO: CommandLimits = {
  heavy_cap: 2,
  min_ram_available_percent: 15,
  max_cpu_percent: 75,
  act_ram_percent: 92,
  memory_policy: "ask",
};

const DEDICATED_AUTO: CommandLimits = {
  heavy_cap: 4,
  min_ram_available_percent: 10,
  max_cpu_percent: 97,
  act_ram_percent: 97,
  memory_policy: "auto",
};

export type ResourceViewSample = ResourceView;

/**
 * Design-shaped resource views for Resources settings tests.
 */
export function sampleResourceView(
  kind:
    | "personal"
    | "dedicated"
    | "manual"
    | "heavy"
    | "memLow"
    | "cpu",
): ResourceViewSample {
  if (kind === "dedicated") {
    return dedicatedView("user", { state: "run", threads: 8 }, false);
  }
  if (kind === "manual") {
    return {
      ...personalView(
        "detected",
        { reason: "cpu_busy", percent: 92 },
        false,
      ),
      limits_mode: "manual",
      limits: {
        ...PERSONAL_AUTO,
        heavy_cap: 3,
        min_ram_available_percent: 20,
      },
      auto_limits: PERSONAL_AUTO,
    };
  }
  if (kind === "heavy") {
    return personalView(
      "detected",
      { reason: "heavy_running", count: 2 },
      false,
    );
  }
  if (kind === "memLow") {
    return personalView(
      "detected",
      {
        reason: "memory_low",
        available_percent: 8,
      },
      false,
    );
  }
  if (kind === "cpu") {
    return personalView(
      "detected",
      { reason: "cpu_busy", percent: 92 },
      false,
    );
  }
  return personalView("detected", { reason: "on_battery" });
}

function personalView(
  source: ResourceView["budget"]["source"],
  reason: PauseReason,
  onBattery = true,
): ResourceViewSample {
  return {
    facts: {
      logical_cpus: 10,
      ram_total_bytes: 32 * GB,
      on_battery: onBattery,
      has_battery: true,
      desktop_session: true,
    },
    detected: "personal",
    budget: {
      profile: "personal",
      source,
      heavy_cap: 2,
      background_threads: 4,
      reserve_cpu_percent: 25,
      reserve_ram_percent: 15,
    },
    limits_mode: "auto",
    limits: PERSONAL_AUTO,
    auto_limits: PERSONAL_AUTO,
    background: { state: "paused", reason },
    fast_indexing: true,
    light_lane: true,
    index_pace: "throttled",
  };
}

function dedicatedView(
  source: ResourceView["budget"]["source"],
  background: ResourceView["background"],
  onBattery: boolean,
): ResourceViewSample {
  return {
    facts: {
      logical_cpus: 10,
      ram_total_bytes: 32 * GB,
      on_battery: onBattery,
      has_battery: true,
      desktop_session: true,
    },
    detected: "personal",
    budget: {
      profile: "dedicated",
      source,
      heavy_cap: 4,
      background_threads: 8,
      reserve_cpu_percent: 0,
      reserve_ram_percent: 10,
    },
    limits_mode: "auto",
    limits: DEDICATED_AUTO,
    auto_limits: DEDICATED_AUTO,
    background,
    fast_indexing: true,
    light_lane: true,
    index_pace: "throttled",
  };
}

/** Applies a chosen profile with design budget numbers. */
export function viewForProfile(
  current: ResourceViewSample,
  profile: DeviceProfile | null,
): ResourceViewSample {
  const next = profile ?? current.detected;
  const source = profile == null ? "detected" : "user";
  if (next === "dedicated") {
    return {
      ...dedicatedView(source, { state: "run", threads: 8 }, false),
      detected: current.detected,
      facts: { ...current.facts, on_battery: false },
    };
  }
  return {
    ...personalView(source, { reason: "on_battery" }),
    detected: current.detected,
    facts: current.facts,
  };
}

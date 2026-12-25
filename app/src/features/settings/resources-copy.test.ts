import { expect, test } from "nsh/test";
import type { CommandLimits, HostFacts, ResourceView } from "../../generated";
import {
  autoLimitsOf,
  backgroundStatusCopy,
  budgetTiles,
  customFieldsHint,
  customLimitFields,
  hardwareLine,
  pauseReasonCopy,
  profileToastText,
} from "./resources-copy";

const FACTS: HostFacts = {
  logical_cpus: 10,
  ram_total_bytes: 32 * 1024 * 1024 * 1024,
  on_battery: true,
  has_battery: true,
  desktop_session: true,
};

const AUTO: CommandLimits = {
  heavy_cap: 2,
  min_ram_available_percent: 15,
  max_cpu_percent: 75,
  act_ram_percent: 95,
  memory_policy: "ask",
};

test("hardware line includes battery only when the machine has one", () => {
  expect(hardwareLine(FACTS)).toBe("10 CPUs · 32 GB RAM · on battery");
  expect(hardwareLine({ ...FACTS, on_battery: false })).toBe(
    "10 CPUs · 32 GB RAM · plugged in",
  );
  expect(
    hardwareLine({ ...FACTS, has_battery: false, on_battery: undefined }),
  ).toBe("10 CPUs · 32 GB RAM");
});

test("each pause reason uses the design copy", () => {
  expect(pauseReasonCopy({ reason: "on_battery" })).toBe("Paused · on battery");
  expect(pauseReasonCopy({ reason: "cpu_busy", percent: 92 })).toBe(
    "Paused · CPU busy (92 %)",
  );
  expect(pauseReasonCopy({ reason: "memory_low", available_percent: 8 })).toBe(
    "Paused · memory low (8 % free)",
  );
  expect(pauseReasonCopy({ reason: "heavy_running", count: 2 })).toBe(
    "Paused · 2 heavy commands running",
  );
  expect(pauseReasonCopy({ reason: "heavy_running", count: 1 })).toBe(
    "Paused · 1 heavy command running",
  );
  expect(
    backgroundStatusCopy({ state: "run", threads: 4 }).label,
  ).toBe("Background work: Running · 4 threads");
});

test("custom markers compare manual fields against auto_limits", () => {
  const draft = {
    heavyCap: 3,
    policy: "ask" as const,
    warnAt: 80,
    actAt: 95,
  };
  expect(customLimitFields("auto", draft, AUTO).count).toBe(0);
  const custom = customLimitFields("manual", draft, AUTO);
  expect(custom.heavy).toBe(true);
  expect(custom.warn).toBe(true);
  expect(custom.policy).toBe(false);
  expect(custom.act).toBe(false);
  expect(custom.count).toBe(2);
  expect(customFieldsHint(2)).toBe("2 fields differ from the profile");
});

test("autoLimitsOf reads ResourceView.auto_limits", () => {
  const view: ResourceView = {
    facts: FACTS,
    detected: "personal",
    budget: {
      profile: "personal",
      source: "detected",
      heavy_cap: 2,
      background_threads: 4,
      reserve_cpu_percent: 25,
      reserve_ram_percent: 15,
    },
    limits_mode: "manual",
    limits: { ...AUTO, heavy_cap: 3 },
    auto_limits: AUTO,
    background: { state: "paused", reason: { reason: "on_battery" } },
    fast_indexing: true,
    index_pace: "throttled",
  };
  expect(autoLimitsOf(view)).toEqual(AUTO);
  expect(autoLimitsOf(view)).toBe(view.auto_limits);
});

test("budget tiles and toast text follow the profile", () => {
  expect(
    budgetTiles({
      profile: "personal",
      source: "detected",
      heavy_cap: 2,
      background_threads: 4,
      reserve_cpu_percent: 25,
      reserve_ram_percent: 15,
    }).map((tile) => tile.value),
  ).toEqual(["2", "4", "25 %", "15 %"]);
  expect(profileToastText("dedicated")).toBe(
    "Profile set to Dedicated server. Limits updated.",
  );
});

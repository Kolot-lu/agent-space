import type {
  CommandClass,
  CommandLimits,
  CommandRun,
  MemoryPolicy,
  SystemLoad,
} from "../../generated";

export type GuardLevel = "ok" | "warn" | "act";

export type GuardView = {
  readonly level: GuardLevel;
  readonly ram: number;
  readonly heavyRunning: number;
  /** Short commands running beside the heavy ones. */
  readonly lightRunning: number;
  readonly warnAt: number;
  readonly actAt: number;
  readonly policy: MemoryPolicy;
};

const HEAVY_CLASSES: ReadonlySet<CommandClass> = new Set([
  "test",
  "e2e",
  "build",
]);

const DEFAULT_WARN_AT = 85;
const DEFAULT_ACT_AT = 95;
const REARM_GAP = 5;

/**
 * Warn threshold as used RAM percent (`100 − min_ram_available_percent`).
 */
export function warnAtFromLimits(limits: CommandLimits): number {
  return 100 - limits.min_ram_available_percent;
}

/**
 * True when the command class counts toward the heavy cap / memory guard.
 */
export function isHeavyClass(cls: CommandClass): boolean {
  return HEAVY_CLASSES.has(cls);
}

/**
 * Running heavy commands the guard may target (never Observed).
 */
export function isKillableHeavy(run: CommandRun): boolean {
  return (
    run.status.type === "running" &&
    run.origin !== "observed" &&
    isHeavyClass(run.class)
  );
}

/**
 * Count of running heavy commands (all origins) for the banner line.
 */
export function countRunningHeavy(runs: readonly CommandRun[]): number {
  let count = 0;
  for (const run of runs) {
    if (run.status.type === "running" && isHeavyClass(run.class) && run.light_lane !== true) {
      count += 1;
    }
  }
  return count;
}

/**
 * Derives banner/dialog level from load, limits and runs.
 * Unknown load → ok.
 */
export function deriveGuardView(
  load: SystemLoad | null | undefined,
  limits: CommandLimits | null | undefined,
  runs: readonly CommandRun[] | null | undefined,
): GuardView {
  const warnAt =
    limits != null ? warnAtFromLimits(limits) : DEFAULT_WARN_AT;
  const actAt = limits?.act_ram_percent ?? DEFAULT_ACT_AT;
  const policy = limits?.memory_policy ?? "ask";
  const heavyRunning = countRunningHeavy(runs ?? []);
  const lightRunning = (runs ?? []).filter(
    (run) => run.status.type === "running" && run.light_lane === true,
  ).length;
  if (load == null) {
    return {
      level: "ok",
      ram: 0,
      heavyRunning,
      lightRunning,
      warnAt,
      actAt,
      policy,
    };
  }
  const ram = load.ram_used_percent;
  const level: GuardLevel =
    ram >= actAt ? "act" : ram >= warnAt ? "warn" : "ok";
  return { level, ram, heavyRunning, lightRunning, warnAt, actAt, policy };
}

/**
 * RAM at or below which a dismissed banner re-arms (warn − 5).
 */
export function bannerRearmAt(warnAt: number): number {
  return Math.max(0, warnAt - REARM_GAP);
}

/**
 * Whether the warn banner should show given dismiss / re-arm state.
 */
export function shouldShowBanner(input: {
  readonly level: GuardLevel;
  readonly dismissed: boolean;
}): boolean {
  return input.level !== "ok" && !input.dismissed;
}

/**
 * Next dismiss flag after a load sample (re-arm when RAM drops enough).
 */
export function nextBannerDismissed(input: {
  readonly ram: number;
  readonly warnAt: number;
  readonly dismissed: boolean;
}): boolean {
  if (input.ram <= bannerRearmAt(input.warnAt)) {
    return false;
  }
  return input.dismissed;
}

/**
 * Whether Ask policy should auto-open the free-memory dialog.
 */
export function shouldAutoOpenAsk(input: {
  readonly level: GuardLevel;
  readonly policy: MemoryPolicy;
  readonly killableHeavyCount: number;
  readonly snoozed: boolean;
  readonly askArmed: boolean;
}): boolean {
  return (
    input.level === "act" &&
    input.policy === "ask" &&
    input.killableHeavyCount >= 1 &&
    !input.snoozed &&
    input.askArmed
  );
}

/**
 * Snooze is active until RAM drops below act or the deadline passes.
 */
export function isSnoozeActive(input: {
  readonly snoozeUntil: number | null;
  readonly ram: number;
  readonly actAt: number;
  readonly now: number;
}): boolean {
  if (input.snoozeUntil == null) {
    return false;
  }
  if (input.ram < input.actAt) {
    return false;
  }
  return input.now < input.snoozeUntil;
}

export const SNOOZE_MS = 10 * 60 * 1000;

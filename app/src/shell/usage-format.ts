import type {
  AccountUsageDto,
  ProviderInfo,
  UsageMeterDto,
  UsageMeterKind,
  UsagePoolDto,
} from "../generated";
import { visibleProviders } from "../dev-mode";
import {
  formatLimitClock,
  formatLimitRemaining,
} from "../features/workspace/limit-copy";
import { formatTokenCount } from "../features/workspace/token-format";
import { availableProviders, displayNameOf } from "../ui";

const DAY_MS = 24 * 60 * 60 * 1000;
const STALE_MS = 10 * 60 * 1000;
const WARN_PERCENT = 80;
const WEEKDAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"] as const;

const KIND_LABEL: Record<UsageMeterKind, string> = {
  window_5h: "5-hour",
  weekly: "Weekly",
  daily: "Daily",
  monthly: "Monthly",
  rate_limit: "Rate",
  unknown: "Usage",
};

export type UsageMeterRow = {
  readonly key: string;
  readonly label: string;
  readonly barPercent: number;
  readonly text: string;
  readonly warn: boolean;
};

export type UsagePoolBlock =
  | {
      readonly kind: "meters";
      readonly key: string;
      readonly rows: readonly UsageMeterRow[];
    }
  | {
      readonly kind: "unavailable";
      readonly key: string;
      readonly line: string;
    };

export type UsageProviderBlock = {
  readonly provider: string;
  readonly name: string;
  readonly empty: string | null;
  readonly pools: readonly UsagePoolBlock[];
  readonly asOf: string | null;
};

/**
 * Short row label: kind words, or `Weekly · Opus` when the pool has a scope.
 */
export function usageMeterLabel(pool: UsagePoolDto, meter: UsageMeterDto): string {
  const base = KIND_LABEL[meter.kind] ?? meter.label;
  if (pool.scope == null || pool.scope === "") {
    return base;
  }
  return `${base} · ${titleCase(pool.scope)}`;
}

/**
 * Bar width 0–100. Unknown percent → empty bar (0).
 */
export function usageBarPercent(usedPercent: number | undefined): number {
  if (usedPercent == null || Number.isNaN(usedPercent)) {
    return 0;
  }
  return Math.max(0, Math.min(100, usedPercent));
}

/**
 * Warn when the meter is at least 80 % used, or status is warning/exceeded.
 */
export function usageMeterWarns(meter: UsageMeterDto): boolean {
  if (meter.status === "warning" || meter.status === "exceeded") {
    return true;
  }
  return meter.used_percent != null && meter.used_percent >= WARN_PERCENT;
}

/**
 * Highest known `used_percent` across snapshots, rounded. `null` when none.
 */
export function highestKnownPercent(
  usage: readonly AccountUsageDto[],
): number | null {
  let max: number | null = null;
  for (const snapshot of usage) {
    for (const pool of snapshot.pools) {
      for (const meter of pool.meters) {
        if (meter.used_percent == null) {
          continue;
        }
        max =
          max == null
            ? meter.used_percent
            : Math.max(max, meter.used_percent);
      }
    }
  }
  if (max == null) {
    return null;
  }
  return Math.round(max);
}

/**
 * Top-bar button: hidden with no snapshots and no available providers.
 */
export function usageButtonVisible(
  usage: readonly AccountUsageDto[],
  providers: readonly ProviderInfo[],
  isReady?: ProviderReady,
): boolean {
  if (usage.some((snapshot) => isConnected(snapshot.provider, isReady))) {
    return true;
  }
  return connectedProviders(providers, isReady).length > 0;
}

/** True when the provider is set up and usable; no predicate means "all". */
export type ProviderReady = (provider: string) => boolean;

function isConnected(provider: string, isReady?: ProviderReady): boolean {
  return isReady == null || isReady(provider);
}

function connectedProviders(
  providers: readonly ProviderInfo[],
  isReady?: ProviderReady,
): ProviderInfo[] {
  return availableProviders(visibleProviders(providers)).filter((provider) =>
    isConnected(provider.id, isReady),
  );
}

/**
 * Button copy: `Usage 72%`, or `Usage` when nothing is known.
 */
export function usageButtonLabel(highest: number | null): string {
  if (highest == null) {
    return "Usage";
  }
  return `Usage ${highest}%`;
}

/**
 * Accessibility name for the usage button.
 */
export function usageButtonA11y(highest: number | null): string {
  if (highest == null) {
    return "Usage and limits";
  }
  return `Usage and limits, highest ${highest} percent`;
}

/**
 * Reset clause: `resets in 2 h 10 min` under 24 h, else `resets Mon 09:00`.
 * A reset time already behind `nowMs` means the reading is outdated: `reset passed`.
 */
export function usageResetCopy(
  resetsAt: number | undefined,
  nowMs: number,
): string | null {
  if (resetsAt == null) {
    return null;
  }
  if (resetsAt <= nowMs) {
    return "reset passed";
  }
  if (resetsAt - nowMs < DAY_MS) {
    return `resets in ${formatLimitRemaining(resetsAt, nowMs)}`;
  }
  const day = WEEKDAYS[new Date(resetsAt).getDay()] ?? "Sun";
  return `resets ${day} ${formatLimitClock(resetsAt)}`;
}

/**
 * Meter trailing text. Missing percent is `unknown`, never `0%`.
 */
export function usageMeterText(meter: UsageMeterDto, nowMs: number): string {
  const reset = usageResetCopy(meter.resets_at, nowMs);
  if (meter.used_percent == null) {
    return reset == null ? "unknown" : `unknown · ${reset}`;
  }
  const shown = `${Math.round(meter.used_percent)}%`;
  return reset == null ? shown : `${shown} · ${reset}`;
}

/**
 * Unavailable pool: label, plus description when present.
 */
export function usageUnavailableLine(pool: UsagePoolDto): string {
  if (pool.description == null || pool.description === "") {
    return pool.label;
  }
  return `${pool.label} · ${pool.description}`;
}

/**
 * Footer `as of HH:MM` when the snapshot is older than 10 minutes.
 */
export function usageAsOf(
  observedAt: number,
  nowMs: number,
): string | null {
  if (nowMs - observedAt <= STALE_MS) {
    return null;
  }
  if (nowMs - observedAt > DAY_MS) {
    const day = WEEKDAYS[new Date(observedAt).getDay()] ?? "Sun";
    return `as of ${day} ${formatLimitClock(observedAt)}`;
  }
  return `as of ${formatLimitClock(observedAt)}`;
}

/**
 * Popover blocks: snapshots first (server order), then available providers
 * with no reading. With `isReady`, only connected (set-up) providers appear.
 */
export function usageProviderBlocks(
  usage: readonly AccountUsageDto[],
  providers: readonly ProviderInfo[],
  nowMs: number,
  isReady?: ProviderReady,
): UsageProviderBlock[] {
  const seen = new Set<string>();
  const blocks: UsageProviderBlock[] = [];
  for (const snapshot of usage) {
    if (!isConnected(snapshot.provider, isReady)) {
      continue;
    }
    seen.add(snapshot.provider);
    blocks.push(blockFromSnapshot(snapshot, providers, nowMs));
  }
  for (const provider of connectedProviders(providers, isReady)) {
    if (seen.has(provider.id)) {
      continue;
    }
    blocks.push({
      provider: provider.id,
      name: provider.display_name,
      empty: "No usage reading yet",
      pools: [],
      asOf: null,
    });
  }
  return blocks;
}

function blockFromSnapshot(
  snapshot: AccountUsageDto,
  providers: readonly ProviderInfo[],
  nowMs: number,
): UsageProviderBlock {
  return {
    provider: snapshot.provider,
    name: displayNameOf(snapshot.provider, providers),
    empty: snapshot.pools.length === 0 ? "No usage reading yet" : null,
    pools: snapshot.pools.map((pool) => poolBlock(snapshot.provider, pool, nowMs)),
    asOf: usageAsOf(snapshot.observed_at, nowMs),
  };
}

function poolBlock(
  provider: string,
  pool: UsagePoolDto,
  nowMs: number,
): UsagePoolBlock {
  if (pool.state === "unavailable") {
    return {
      kind: "unavailable",
      key: `${provider}:${pool.id}`,
      line: usageUnavailableLine(pool),
    };
  }
  return {
    kind: "meters",
    key: `${provider}:${pool.id}`,
    rows: pool.meters.map((meter) => ({
      key: `${provider}:${pool.id}:${meter.id}`,
      label: usageMeterLabel(pool, meter),
      barPercent: usageBarPercent(meter.used_percent),
      text: usageMeterText(meter, nowMs),
      warn: usageMeterWarns(meter),
    })),
  };
}

/**
 * Token total with a unit word: `0 tokens`, `12.4k tokens`, `1.1M tokens`.
 */
export function formatTokenAmount(n: number): string {
  return `${formatTokenCount(n)} tokens`;
}

function titleCase(value: string): string {
  const trimmed = value.trim();
  if (trimmed === "") {
    return trimmed;
  }
  return trimmed.charAt(0).toUpperCase() + trimmed.slice(1);
}

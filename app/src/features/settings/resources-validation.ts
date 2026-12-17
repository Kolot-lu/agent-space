import type { CommandLimits, MemoryPolicy } from "../../generated";

export type ResourcesDraft = {
  readonly heavyCap: number;
  readonly policy: MemoryPolicy;
  readonly warnAt: number;
  readonly actAt: number;
};

export type ResourcesFieldErrors = {
  readonly warnAt: string | null;
  readonly actAt: string | null;
};

const MIN_PERCENT = 50;
const MAX_PERCENT = 99;

/**
 * Validates warn/act percent drafts (50–99, warn &lt; act).
 */
export function validateResourcesDraft(
  draft: ResourcesDraft,
): ResourcesFieldErrors {
  const warnAt = percentError(draft.warnAt, "Warn at");
  const actAt = percentError(draft.actAt, "Act at");
  if (warnAt == null && actAt == null && draft.warnAt >= draft.actAt) {
    return {
      warnAt: "Warn at must be below Act at.",
      actAt: "Act at must be above Warn at.",
    };
  }
  return { warnAt, actAt };
}

/**
 * True when the draft can be saved.
 */
export function resourcesDraftValid(draft: ResourcesDraft): boolean {
  const errors = validateResourcesDraft(draft);
  return errors.warnAt == null && errors.actAt == null;
}

/**
 * Builds wire limits from a validated draft, keeping max_cpu_percent.
 */
export function limitsFromResourcesDraft(
  draft: ResourcesDraft,
  current: CommandLimits,
): CommandLimits {
  return {
    heavy_cap: draft.heavyCap,
    min_ram_available_percent: 100 - draft.warnAt,
    max_cpu_percent: current.max_cpu_percent,
    act_ram_percent: draft.actAt,
    memory_policy: draft.policy,
  };
}

/**
 * Draft values from current limits.
 */
export function draftFromLimits(limits: CommandLimits): ResourcesDraft {
  return {
    heavyCap: limits.heavy_cap,
    policy: limits.memory_policy,
    warnAt: 100 - limits.min_ram_available_percent,
    actAt: limits.act_ram_percent,
  };
}

function percentError(value: number, label: string): string | null {
  if (!Number.isFinite(value) || !Number.isInteger(value)) {
    return `${label} must be a whole number.`;
  }
  if (value < MIN_PERCENT || value > MAX_PERCENT) {
    return `${label} must be between ${MIN_PERCENT} and ${MAX_PERCENT}.`;
  }
  return null;
}

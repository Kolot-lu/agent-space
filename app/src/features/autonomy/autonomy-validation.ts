import type { AutonomyMode, AutonomyPolicy, Budget } from "../../generated";
import { formatTokenCount } from "../workspace/token-format";
export const MAX_TOKEN_BUDGET = 1_000_000_000_000;
export const MIN_FAILURES = 1;
export const MAX_FAILURES = 10;
export const MIN_MINUTES = 1;
export const MAX_MINUTES = 10_080;
/** Saved when the failure stop is off; the wire field is required. */
export const FAILURES_WHEN_OFF = MAX_FAILURES;

export type AutonomyDraft = {
  readonly mode: AutonomyMode;
  readonly tokensOn: boolean;
  readonly tokensText: string;
  readonly minutesOn: boolean;
  readonly minutesText: string;
  readonly failuresOn: boolean;
  readonly failuresText: string;
};

export type AutonomyFieldErrors = {
  readonly tokens: string | null;
  readonly minutes: string | null;
  readonly failures: string | null;
};

/**
 * Parses a token budget: whole number, optional `k` / `M` suffix.
 */
export function parseTokenBudget(text: string): number | null {
  const trimmed = text.trim();
  const match = /^(\d+)([kKmM])?$/.exec(trimmed);
  if (match == null) {
    return null;
  }
  const base = Number.parseInt(match[1] ?? "", 10);
  if (!Number.isFinite(base) || base <= 0) {
    return null;
  }
  const suffix = match[2]?.toLowerCase();
  const value =
    suffix === "k" ? base * 1_000 : suffix === "m" ? base * 1_000_000 : base;
  if (value > MAX_TOKEN_BUDGET) {
    return null;
  }
  return value;
}

export function tokenBudgetError(text: string): string | null {
  if (parseTokenBudget(text) == null) {
    return "Enter a token budget such as 500k or 5M.";
  }
  return null;
}

export function minutesBudgetError(text: string): string | null {
  const value = parseWhole(text);
  if (value == null || value < MIN_MINUTES || value > MAX_MINUTES) {
    return `Minutes must be from ${MIN_MINUTES} to ${MAX_MINUTES}.`;
  }
  return null;
}

export function failuresError(text: string): string | null {
  const value = parseWhole(text);
  if (value == null || value < MIN_FAILURES || value > MAX_FAILURES) {
    return `Failures must be from ${MIN_FAILURES} to ${MAX_FAILURES}.`;
  }
  return null;
}

export function validateAutonomyDraft(draft: AutonomyDraft): AutonomyFieldErrors {
  return {
    tokens: draft.tokensOn ? tokenBudgetError(draft.tokensText) : null,
    minutes: draft.minutesOn ? minutesBudgetError(draft.minutesText) : null,
    failures: draft.failuresOn ? failuresError(draft.failuresText) : null,
  };
}

export function autonomyDraftValid(draft: AutonomyDraft): boolean {
  const errors = validateAutonomyDraft(draft);
  return errors.tokens == null && errors.minutes == null && errors.failures == null;
}

export function draftFromPolicy(policy: AutonomyPolicy): AutonomyDraft {
  const tokens = policy.budget.max_tokens;
  const minutes = policy.budget.max_minutes;
  return {
    mode: policy.mode,
    tokensOn: tokens != null,
    tokensText: tokens != null ? tokenBudgetText(tokens) : "5M",
    minutesOn: minutes != null,
    minutesText: minutes != null ? String(minutes) : "60",
    failuresOn: policy.max_consecutive_failures < FAILURES_WHEN_OFF,
    failuresText: String(
      policy.max_consecutive_failures < FAILURES_WHEN_OFF
        ? policy.max_consecutive_failures
        : 3,
    ),
  };
}

export function policyFromDraft(draft: AutonomyDraft): AutonomyPolicy | null {
  if (!autonomyDraftValid(draft)) {
    return null;
  }
  const budget: Budget = {};
  if (draft.tokensOn) {
    const tokens = parseTokenBudget(draft.tokensText);
    if (tokens == null) {
      return null;
    }
    budget.max_tokens = tokens;
  }
  if (draft.minutesOn) {
    const minutes = parseWhole(draft.minutesText);
    if (minutes == null) {
      return null;
    }
    budget.max_minutes = minutes;
  }
  const failures = draft.failuresOn
    ? parseWhole(draft.failuresText)
    : FAILURES_WHEN_OFF;
  if (failures == null) {
    return null;
  }
  return {
    mode: draft.mode,
    max_consecutive_failures: failures,
    budget,
  };
}

export function draftsEqual(a: AutonomyDraft, b: AutonomyDraft): boolean {
  return (
    a.mode === b.mode &&
    a.tokensOn === b.tokensOn &&
    a.tokensText === b.tokensText &&
    a.minutesOn === b.minutesOn &&
    a.minutesText === b.minutesText &&
    a.failuresOn === b.failuresOn &&
    a.failuresText === b.failuresText
  );
}

function tokenBudgetText(tokens: number): string {
  const compact = formatTokenCount(tokens);
  return parseTokenBudget(compact) === tokens ? compact : String(tokens);
}

function parseWhole(text: string): number | null {
  const trimmed = text.trim();
  if (!/^\d+$/.test(trimmed)) {
    return null;
  }
  const value = Number.parseInt(trimmed, 10);
  return Number.isFinite(value) ? value : null;
}

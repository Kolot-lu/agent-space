import type { ContextUsage } from "../../generated";

/** Share of the window at which the meter turns warning / danger. */
export const CONTEXT_WARN_PERCENT = 80;
export const CONTEXT_FAIL_PERCENT = 95;

export type ContextMeterTone = "default" | "warn" | "fail";

export type ContextMeter = {
  readonly percent: number;
  /** `144K / 400K` */
  readonly label: string;
  readonly tone: ContextMeterTone;
  readonly tooltip: string;
};

/**
 * Compact token count for the meter: `950`, `39K`, `144K`, `1M`, `1.5M`.
 */
export function formatContextTokens(tokens: number): string {
  const value = Number.isFinite(tokens) ? Math.max(0, Math.round(tokens)) : 0;
  if (value < 1_000) {
    return String(value);
  }
  if (value < 1_000_000) {
    return `${Math.round(value / 1_000)}K`;
  }
  const millions = Math.round(value / 100_000) / 10;
  return `${Number.isInteger(millions) ? millions.toFixed(0) : millions.toFixed(1)}M`;
}

/**
 * Meter for an agent's context window. The window comes from the provider's own report
 * first, then the model catalog; the meter is hidden when the use or the window is unknown.
 */
export function contextMeter(
  usage: ContextUsage | undefined | null,
  catalogWindow?: number | null,
): ContextMeter | null {
  if (usage == null) {
    return null;
  }
  const window = usage.window_tokens > 0 ? usage.window_tokens : (catalogWindow ?? 0);
  if (window <= 0) {
    return null;
  }
  const percent = Math.min(100, Math.round((usage.used_tokens / window) * 100));
  const tone: ContextMeterTone =
    percent >= CONTEXT_FAIL_PERCENT ? "fail" : percent >= CONTEXT_WARN_PERCENT ? "warn" : "default";
  const used = formatContextTokens(usage.used_tokens);
  const total = formatContextTokens(window);
  return {
    percent,
    label: `${used} / ${total}`,
    tone,
    tooltip: `Context window: ${used} of ${total} tokens used (${percent}%). This is what the agent holds in mind right now, not the tokens billed so far.`,
  };
}

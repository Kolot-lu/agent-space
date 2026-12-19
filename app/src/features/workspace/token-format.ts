import type { Agent, TokenUsage } from "../../generated";

const UNIT_K = 1_000;
const UNIT_M = 1_000_000;
const UNIT_B = 1_000_000_000;

/**
 * Compact lifetime token count: `0`, `950`, `12.4k`, `384k`, `1.2M`, `12M`.
 */
export function formatTokenCount(n: number): string {
  if (!Number.isFinite(n) || n <= 0) {
    return "0";
  }
  const value = Math.round(n);
  if (value < UNIT_K) {
    return String(value);
  }
  if (value < UNIT_M) {
    return formatUnit(value / UNIT_K, "k", UNIT_M / UNIT_K, "M");
  }
  if (value < UNIT_B) {
    return formatUnit(value / UNIT_M, "M", UNIT_B / UNIT_M, "B");
  }
  return formatUnit(value / UNIT_B, "B");
}

/**
 * Sum of the four usage counters.
 */
export function totalTokens(usage: TokenUsage): number {
  return (
    finiteCount(usage.input) +
    finiteCount(usage.output) +
    finiteCount(usage.cache_read) +
    finiteCount(usage.cache_write)
  );
}

/**
 * Project lifetime total across every agent.
 */
export function projectTokens(agents: readonly Agent[]): number {
  let sum = 0;
  for (const agent of agents) {
    sum += totalTokens(agent.token_usage);
  }
  return sum;
}

/**
 * Breakdown for the agent token chip: `384k in · 52k out · …`, omitting zeros.
 */
export function formatTokenUsageDetail(usage: TokenUsage): string {
  const parts: string[] = [];
  pushPart(parts, usage.input, "in");
  pushPart(parts, usage.output, "out");
  pushPart(parts, usage.cache_read, "cache read");
  pushPart(parts, usage.cache_write, "cache write");
  return parts.join(" · ");
}

function formatUnit(
  scaled: number,
  suffix: string,
  promoteAt?: number,
  nextSuffix?: string,
): string {
  const decimalsBelow = suffix === "k" ? 100 : 10;
  if (scaled < decimalsBelow) {
    const oneDecimal = Math.round(scaled * 10) / 10;
    if (oneDecimal < decimalsBelow) {
      return `${stripTrailingZero(oneDecimal)}${suffix}`;
    }
    scaled = oneDecimal;
  }
  const rounded = Math.round(scaled);
  if (
    promoteAt != null &&
    nextSuffix != null &&
    rounded >= promoteAt
  ) {
    return formatUnit(rounded / promoteAt, nextSuffix);
  }
  return `${rounded}${suffix}`;
}

function stripTrailingZero(value: number): string {
  const text = value.toFixed(1);
  return text.endsWith(".0") ? text.slice(0, -2) : text;
}

function finiteCount(n: number): number {
  return Number.isFinite(n) && n > 0 ? n : 0;
}

function pushPart(parts: string[], count: number, label: string): void {
  if (count > 0) {
    parts.push(`${formatTokenCount(count)} ${label}`);
  }
}

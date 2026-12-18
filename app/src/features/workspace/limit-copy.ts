import type { AgentStatus, LimitState } from "../../generated";
import { formatCoordinatorTime } from "../settings/project-general/identity-diff";

/** Snake-case limit kinds from the wire. */
export type LimitKindName =
  | "window_5h"
  | "weekly"
  | "rate_limit"
  | "unknown";

const KIND_WORDS: Record<LimitKindName, string> = {
  window_5h: "5-hour window",
  weekly: "weekly limit",
  rate_limit: "rate limit",
  unknown: "usage limit",
};

/**
 * Human words for a limit kind (`window_5h` → "5-hour window").
 */
export function limitKindWords(kind: string): string {
  if (kind in KIND_WORDS) {
    return KIND_WORDS[kind as LimitKindName];
  }
  return KIND_WORDS.unknown;
}

/**
 * Local 24h clock `HH:MM`.
 */
export function formatLimitClock(ms: number): string {
  return formatCoordinatorTime(ms);
}

/**
 * Relative wait: `N min` or `N h M min` (at least `1 min` when positive).
 */
export function formatLimitRemaining(
  targetMs: number,
  nowMs: number = Date.now(),
): string {
  const totalMinutes = Math.max(1, Math.ceil((targetMs - nowMs) / 60_000));
  if (totalMinutes < 60) {
    return `${totalMinutes} min`;
  }
  const hours = Math.floor(totalMinutes / 60);
  const minutes = totalMinutes % 60;
  if (minutes === 0) {
    return `${hours} h`;
  }
  return `${hours} h ${minutes} min`;
}

/**
 * Active limit row for an agent, if any.
 */
export function limitForAgent(
  limits: readonly LimitState[],
  agentId: string,
  status: AgentStatus,
): LimitState | null {
  const byId = limits.find((limit) => limit.agents.includes(agentId));
  if (byId != null) {
    return byId;
  }
  if (status.type !== "waiting_limit") {
    return null;
  }
  const byProvider = limits.find(
    (limit) => limit.provider === status.provider,
  );
  if (byProvider != null) {
    return byProvider;
  }
  return null;
}

/**
 * Limit row for UI: `list_limits` match, or a fallback from agent status.
 */
export function limitForAgentView(
  limits: readonly LimitState[],
  agentId: string,
  status: AgentStatus,
  providerName: string,
  nowMs: number = Date.now(),
): LimitState | null {
  const matched = limitForAgent(limits, agentId, status);
  if (matched != null) {
    return matched;
  }
  if (status.type !== "waiting_limit") {
    return null;
  }
  const resetsAt = status.resets_at;
  return {
    provider: status.provider,
    provider_name: providerName !== "" ? providerName : status.provider,
    kind: "unknown",
    ...(resetsAt != null ? { resets_at: resetsAt } : {}),
    next_check_at: resetsAt ?? nowMs + 5 * 60_000,
    agents: [agentId],
  };
}

/**
 * True when the wire status is waiting on a provider limit.
 */
export function isWaitingLimit(status: AgentStatus): boolean {
  return status.type === "waiting_limit";
}

export type LimitTiming = {
  readonly knownReset: boolean;
  /** Clock time used in "resumes" / "checking again" / "until". */
  readonly atMs: number;
};

/**
 * Prefer `resets_at`; fall back to `next_check_at` when the reset is unknown.
 */
export function limitTiming(limit: LimitState): LimitTiming {
  if (limit.resets_at != null) {
    return { knownReset: true, atMs: limit.resets_at };
  }
  return { knownReset: false, atMs: limit.next_check_at };
}

/**
 * Header pill: "Waiting for limit · resumes HH:MM" / "· checking again HH:MM".
 */
export function limitPillLabel(limit: LimitState): string {
  const timing = limitTiming(limit);
  const clock = formatLimitClock(timing.atMs);
  if (timing.knownReset) {
    return `Waiting for limit · resumes ${clock}`;
  }
  return `Waiting for limit · checking again ${clock}`;
}

/**
 * Faint header detail: "<Provider> <kind> · N min".
 */
export function limitPillDetail(
  limit: LimitState,
  nowMs: number = Date.now(),
): string {
  const timing = limitTiming(limit);
  return `${limit.provider_name} ${limitKindWords(limit.kind)} · ${formatLimitRemaining(timing.atMs, nowMs)}`;
}

/**
 * Banner headline timing clause after the em dash.
 */
export function limitBannerWhen(
  limit: LimitState,
  nowMs: number = Date.now(),
): string {
  const timing = limitTiming(limit);
  const clock = formatLimitClock(timing.atMs);
  if (timing.knownReset) {
    return `resumes at ${clock} (in ${formatLimitRemaining(timing.atMs, nowMs)})`;
  }
  return `checking again at ${clock}`;
}

/**
 * Banner title: "<agent> is waiting for the <Provider> limit".
 */
export function limitBannerTitle(agentName: string, limit: LimitState): string {
  return `${agentName} is waiting for the ${limit.provider_name} limit`;
}

/**
 * Banner second line (no account name in v1).
 */
export function limitBannerBody(limit: LimitState): string {
  return `${limit.provider_name} ${limitKindWords(limit.kind)}. The agent keeps its context and continues automatically.`;
}

/**
 * Top-bar chip label.
 */
export function limitChipLabel(limit: LimitState): string {
  if (limit.resets_at != null) {
    return `${limit.provider_name} limited until ${formatLimitClock(limit.resets_at)}`;
  }
  return `${limit.provider_name} limited`;
}

/**
 * Top-bar chip tooltip.
 */
export function limitChipTooltip(
  limit: LimitState,
  nowMs: number = Date.now(),
): string {
  const timing = limitTiming(limit);
  return `${limitKindWords(limit.kind)} · resumes in ${formatLimitRemaining(timing.atMs, nowMs)}`;
}

/**
 * Sidebar right-side / status hint.
 */
export function limitSidebarHint(status: AgentStatus): string {
  if (status.type !== "waiting_limit") {
    return "waiting for limit";
  }
  if (status.resets_at == null) {
    return "waiting for limit";
  }
  return `waiting for limit until ${formatLimitClock(status.resets_at)}`;
}

/**
 * Transcript note for a `limit_hit` event.
 */
export function limitTranscriptText(input: {
  readonly providerName: string;
  readonly kind: string;
  readonly resetsAt?: number;
}): string {
  const kind = limitKindWords(input.kind);
  const prefix = `${input.providerName} limit reached (${kind}).`;
  if (input.resetsAt != null) {
    return `${prefix} Resumes at ${formatLimitClock(input.resetsAt)}.`;
  }
  return `${prefix} Waiting for the reset.`;
}

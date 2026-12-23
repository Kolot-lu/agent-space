import type { AgentStatus } from "../../generated";
import { statusToken, type StatusKind } from "../../ui";
import { formatLimitClock, limitSidebarHint } from "./limit-copy";

/** Presentation of a wire {@link AgentStatus} for sidebar rows and badges. */
export type AgentStatusView = {
  readonly kind: StatusKind;
  /** Short status word for badges and accessibility. */
  readonly label: string;
  /** Sidebar hint (status word or short detail). */
  readonly hint: string;
  /** Background class for the status dot. */
  readonly dotClass: string;
};

/**
 * Maps every {@link AgentStatus} variant to design colours and labels.
 * Keep all status presentation here — do not scatter string switches in UI.
 * `queuePosition` (1-based) marks an agent waiting for a session slot.
 */
export function mapAgentStatus(
  status: AgentStatus,
  queuePosition: number | null = null,
): AgentStatusView {
  if (queuePosition != null && (status.type === "created" || status.type === "asleep")) {
    return view("queued", "Queued", `waiting for a slot (#${queuePosition})`);
  }
  switch (status.type) {
    case "created":
      return view("queued", "Created", "created");
    case "starting":
      return view("running", "Starting", "starting");
    case "idle":
      return view("idle", "Idle", "idle");
    case "running":
      return view("running", "Running", "running");
    case "waiting_permission":
      return view("permission", "Permission", "permission");
    case "waiting_limit":
      return view("waiting", "Limit", limitSidebarHint(status));
    case "pausing":
      return view("paused", "Pausing", "pausing");
    case "paused":
      return view("paused", "Paused", "paused");
    case "asleep":
      return view("asleep", "Asleep", "asleep");
    case "stopped":
      return view("idle", "Stopped", "stopped");
    case "failed":
      return view("failed", "Failed", "failed");
    default: {
      const _exhaustive: never = status;
      return _exhaustive;
    }
  }
}

function view(kind: StatusKind, label: string, hint: string): AgentStatusView {
  return {
    kind,
    label,
    hint,
    dotClass: statusToken(kind).dotClass,
  };
}

/**
 * Status pill text in the agent detail header: asleep and queued agents say what
 * happens next.
 */
export function agentStatusPillLabel(
  status: AgentStatus,
  queuePosition: number | null,
): string {
  const view = mapAgentStatus(status, queuePosition);
  if (view.kind === "queued" && queuePosition != null) {
    return `Queued for a session slot (#${queuePosition})`;
  }
  if (view.kind === "asleep") {
    return "Asleep · wakes on your next message";
  }
  return view.label;
}

/**
 * Right-side sidebar slot while waiting on a provider limit.
 * Clock only when `resets_at` is known (design); full phrase lives in
 * {@link mapAgentStatus}'s `hint`.
 */
export function limitResumeHint(status: AgentStatus): string | null {
  if (status.type !== "waiting_limit" || status.resets_at == null) {
    return null;
  }
  return formatLimitClock(status.resets_at);
}

/** Badge className for the mapped status kind. */
export function agentStatusBadgeClass(kind: StatusKind): string {
  return statusToken(kind).className;
}

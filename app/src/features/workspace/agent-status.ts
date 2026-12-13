import type { AgentStatus } from "../../generated";
import { statusToken, type StatusKind } from "../../ui";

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

const DOT: Record<StatusKind, string> = {
  running: "bg-s-run",
  idle: "bg-s-idle",
  waiting: "bg-s-wait",
  permission: "bg-s-perm",
  paused: "bg-s-pause",
  failed: "bg-s-fail",
  done: "bg-s-done",
  queued: "bg-s-queue",
  todo: "bg-s-idle",
  review: "bg-s-wait",
};

/**
 * Maps every {@link AgentStatus} variant to design colours and labels.
 * Keep all status presentation here — do not scatter string switches in UI.
 */
export function mapAgentStatus(status: AgentStatus): AgentStatusView {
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
      return view("waiting", "Limit", limitHint(status));
    case "pausing":
      return view("paused", "Pausing", "pausing");
    case "paused":
      return view("paused", "Paused", "paused");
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
    dotClass: DOT[kind],
  };
}

/**
 * Resume-time hint for limit waiting when the wire provides `resets_at`.
 * Otherwise null (sidebar shows nothing in that slot).
 */
export function limitResumeHint(status: AgentStatus): string | null {
  if (status.type !== "waiting_limit" || status.resets_at == null) {
    return null;
  }
  const date = new Date(status.resets_at);
  const hh = String(date.getHours()).padStart(2, "0");
  const mm = String(date.getMinutes()).padStart(2, "0");
  return `${hh}:${mm}`;
}

function limitHint(
  status: Extract<AgentStatus, { type: "waiting_limit" }>,
): string {
  return limitResumeHint(status) ?? "limit";
}

/** Badge className for the mapped status kind. */
export function agentStatusBadgeClass(kind: StatusKind): string {
  return statusToken(kind).className;
}

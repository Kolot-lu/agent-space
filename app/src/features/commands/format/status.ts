import type { AgentId, CommandStatus, Killer } from "../../../generated";

export type ExitPillKind = "success" | "failed" | "killed" | "cancelled";

export type ExitPillView = {
  readonly kind: ExitPillKind;
  readonly label: string;
};

/**
 * Exit / result pill for a finished status.
 */
export function exitPill(status: CommandStatus): ExitPillView | null {
  switch (status.type) {
    case "exited":
      return status.code === 0
        ? { kind: "success", label: `Success · ${status.code}` }
        : { kind: "failed", label: `Failed · ${status.code}` };
    case "failed":
      return { kind: "failed", label: "Failed" };
    case "killed":
      return { kind: "killed", label: "Killed" };
    case "cancelled":
      return { kind: "cancelled", label: "Cancelled" };
    default:
      return null;
  }
}

/**
 * Note under a finished row (kill reason, failure message, or empty).
 */
export function finishedNote(
  status: CommandStatus,
  agentName: (id: AgentId) => string,
): string {
  switch (status.type) {
    case "killed":
      return `Killed by ${killerLabel(status.by, agentName)}: ${status.reason}`;
    case "failed":
      return status.message;
    case "cancelled":
      return `Cancelled by ${killerLabel(status.by, agentName)}`;
    default:
      return "";
  }
}

/**
 * Who stopped a command, in plain words.
 */
export function killerLabel(
  by: Killer,
  agentName: (id: AgentId) => string,
): string {
  switch (by.type) {
    case "user":
      return "you";
    case "guard":
      return "memory guard";
    case "coordinator": {
      const id = killerAgentId(by);
      return id != null ? agentName(id) : "coordinator";
    }
    case "agent": {
      const id = killerAgentId(by);
      return id != null ? agentName(id) : "agent";
    }
    default: {
      const _exhaustive: never = by;
      return _exhaustive;
    }
  }
}

/**
 * Extracts an agent id from a Killer wire value (newtype tag is opaque in TS).
 */
function killerAgentId(by: Killer): AgentId | null {
  if (typeof by !== "object" || by == null) {
    return null;
  }
  const record = by as Record<string, unknown>;
  if (typeof record.id === "string") {
    return record.id;
  }
  for (const [key, value] of Object.entries(record)) {
    if (key !== "type" && typeof value === "string") {
      return value;
    }
  }
  return null;
}

import type { AgentStatus } from "../generated";

/**
 * Statuses that block daemon shutdown (same set as `is_busy_status` in the daemon).
 * Idle agents do not block.
 */
export function isBusyAgentStatus(status: AgentStatus): boolean {
  switch (status.type) {
    case "starting":
    case "running":
    case "waiting_permission":
    case "waiting_limit":
    case "pausing":
      return true;
    default:
      return false;
  }
}

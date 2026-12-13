import type { AgentId, Message } from "../../generated";

/**
 * Counts unread mailbox messages addressed to a specific agent.
 */
export function countUnreadForAgent(
  messages: readonly Message[],
  agentId: AgentId,
): number {
  let count = 0;
  for (const message of messages) {
    if (message.read_at != null) {
      continue;
    }
    if (message.to.type !== "agent") {
      continue;
    }
    if (message.to.id === agentId) {
      count += 1;
    }
  }
  return count;
}

/**
 * Builds unread counts keyed by recipient agent id.
 */
export function unreadCountsByAgent(
  messages: readonly Message[],
): Map<AgentId, number> {
  const counts = new Map<AgentId, number>();
  for (const message of messages) {
    if (message.read_at != null) {
      continue;
    }
    if (message.to.type !== "agent") {
      continue;
    }
    counts.set(message.to.id, (counts.get(message.to.id) ?? 0) + 1);
  }
  return counts;
}

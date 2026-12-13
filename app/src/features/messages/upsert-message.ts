import type { Agent, AgentId, Message, Recipient, Sender } from "../../generated";

/**
 * Inserts or replaces a message by id. New messages go to the front (newest first).
 */
export function upsertMessage(
  messages: readonly Message[],
  updated: Message,
): Message[] {
  const without = messages.filter((m) => m.id !== updated.id);
  const existed = without.length !== messages.length;
  if (!existed) {
    return [updated, ...without];
  }
  const index = messages.findIndex((m) => m.id === updated.id);
  const next = [...without];
  next.splice(index, 0, updated);
  return next;
}

/**
 * Counts unread mailbox messages (`read_at` absent).
 */
export function countUnreadMessages(messages: readonly Message[]): number {
  let count = 0;
  for (const message of messages) {
    if (message.read_at == null) {
      count += 1;
    }
  }
  return count;
}

/**
 * True when the message involves the given agent as sender or recipient.
 */
export function messageInvolvesAgent(
  message: Message,
  agentId: AgentId,
): boolean {
  if (message.from.type === "agent" && message.from.id === agentId) {
    return true;
  }
  if (message.to.type === "agent" && message.to.id === agentId) {
    return true;
  }
  return false;
}

/**
 * Filters messages by agent id, or returns all when `agentId` is null.
 */
export function filterMessagesByAgent(
  messages: readonly Message[],
  agentId: AgentId | null,
): Message[] {
  if (agentId == null) {
    return [...messages];
  }
  return messages.filter((m) => messageInvolvesAgent(m, agentId));
}

/**
 * Display name for a message sender.
 */
export function senderLabel(
  from: Sender,
  agents: readonly Agent[],
): string {
  switch (from.type) {
    case "user":
      return "You";
    case "system":
      return "System";
    case "agent":
      return agents.find((a) => a.id === from.id)?.name ?? "Agent";
    default: {
      const _exhaustive: never = from;
      return _exhaustive;
    }
  }
}

/**
 * Display name for a message recipient.
 */
export function recipientLabel(
  to: Recipient,
  agents: readonly Agent[],
): string {
  switch (to.type) {
    case "broadcast":
      return "All";
    case "role":
      return to.name;
    case "agent":
      return agents.find((a) => a.id === to.id)?.name ?? "Agent";
    default: {
      const _exhaustive: never = to;
      return _exhaustive;
    }
  }
}

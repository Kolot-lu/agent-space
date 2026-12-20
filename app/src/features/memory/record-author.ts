import type { Agent, Sender } from "../../generated";
import { formatRelativeTime } from "./format";

/**
 * Author line for a record: agent name, "You" for the user, or "System".
 */
export function authorLabel(
  author: Sender,
  agents: readonly Agent[],
): string {
  if (author.type === "user") {
    return "You";
  }
  if (author.type === "system") {
    return "System";
  }
  const match = agents.find((agent) => agent.id === author.id);
  return match?.name ?? "Agent";
}

/** "coordinator · 2 d ago" for the inspector Written by row. */
export function writtenByLine(
  author: Sender,
  createdAt: number,
  nowMs: number,
  agents: readonly Agent[],
): string {
  return `${authorLabel(author, agents)} · ${formatRelativeTime(createdAt, nowMs)}`;
}

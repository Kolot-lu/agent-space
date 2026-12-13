import type { AgentEvent } from "../../generated";

/**
 * Merges history and live timeline events by `seq`: dedupe, ascending order.
 * Later sources win on the same seq (live over history).
 */
export function mergeAgentEvents(
  history: readonly AgentEvent[],
  live: readonly AgentEvent[],
): AgentEvent[] {
  const bySeq = new Map<number, AgentEvent>();
  for (const event of history) {
    bySeq.set(event.seq, event);
  }
  for (const event of live) {
    bySeq.set(event.seq, event);
  }
  return [...bySeq.values()].sort((a, b) => a.seq - b.seq);
}

/**
 * Appends one live event without dropping earlier seqs or duplicating.
 */
export function appendLiveEvent(
  events: readonly AgentEvent[],
  next: AgentEvent,
): AgentEvent[] {
  return mergeAgentEvents(events, [next]);
}

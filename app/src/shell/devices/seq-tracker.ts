import type { AgentId, Event, Outcome } from "../../generated";

/** Highest event seq seen per agent on one device link. */
export type SeqTracker = {
  readonly observeEvent: (event: Event) => void;
  readonly observeOutcome: (outcome: Outcome) => void;
  readonly lastSeen: (agent: AgentId) => number;
  readonly agents: () => readonly AgentId[];
};

export function createSeqTracker(): SeqTracker {
  const seen = new Map<AgentId, number>();
  const note = (agent: AgentId, seq: number): void => {
    seen.set(agent, Math.max(seen.get(agent) ?? 0, seq));
  };
  return {
    observeEvent: (event) => {
      if (event.type === "agent_event_appended") {
        note(event.event.agent_id, event.event.seq);
      }
    },
    observeOutcome: (outcome) => {
      if (outcome.status === "success" && outcome.output.type === "agent_events") {
        for (const e of outcome.output.events) {
          note(e.agent_id, e.seq);
        }
      }
    },
    lastSeen: (agent) => seen.get(agent) ?? 0,
    agents: () => [...seen.keys()],
  };
}

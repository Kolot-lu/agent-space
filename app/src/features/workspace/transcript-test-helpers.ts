import type { AgentEvent, AgentEventKind } from "../../generated";

export const TRANSCRIPT_TEST_AGENT = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

export function kindEvent(seq: number, kind: AgentEventKind): AgentEvent {
  return { agent_id: TRANSCRIPT_TEST_AGENT, seq, at: seq, kind };
}

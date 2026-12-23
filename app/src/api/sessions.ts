import type {
  Agent,
  AgentId,
  SessionPolicy,
  SessionSlots,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/** Stored session policy and the automatic live-session cap of this device. */
export type SessionPolicyView = {
  readonly policy: SessionPolicy;
  readonly autoCap: number;
};

/**
 * Reads the idle timeouts and the live-session cap (`get_session_policy`).
 */
export async function getSessionPolicy(
  client: DaemonClient,
): Promise<SessionPolicyView> {
  const outcome = await client.request({ type: "get_session_policy" });
  const output = expectOutput(outcome, "session_policy", "get_session_policy");
  return { policy: output.policy, autoCap: output.auto_cap };
}

/**
 * Stores a new session policy (`set_session_policy`).
 */
export async function setSessionPolicy(
  client: DaemonClient,
  policy: SessionPolicy,
): Promise<SessionPolicyView> {
  const outcome = await client.request({ type: "set_session_policy", policy });
  const output = expectOutput(outcome, "session_policy", "set_session_policy");
  return { policy: output.policy, autoCap: output.auto_cap };
}

/**
 * Live sessions, the cap, the start queue and asleep agents (`get_session_slots`).
 */
export async function getSessionSlots(client: DaemonClient): Promise<SessionSlots> {
  const outcome = await client.request({ type: "get_session_slots" });
  return expectOutput(outcome, "session_slots", "get_session_slots").slots;
}

/** Agent commands that close, start or reopen a session. */
export type SessionAgentCommand = "sleep_agent" | "wake_agent" | "start_queued_now";

/**
 * Sleeps an idle agent, wakes an asleep one or starts a queued one over the cap.
 */
export async function runSessionCommand(
  client: DaemonClient,
  type: SessionAgentCommand,
  agent: AgentId,
): Promise<Agent> {
  const outcome = await client.request({ type, agent });
  return expectOutput(outcome, "agent", type).agent;
}

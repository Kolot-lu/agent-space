import type { AgentStatus } from "../../generated";

/** Which agent controls are enabled for the current status. */
export type AgentActionFlags = {
  readonly canPause: boolean;
  readonly canResume: boolean;
  readonly canStop: boolean;
  readonly canSend: boolean;
};

/**
 * True for statuses where the agent session is finished (`stopped` / `failed`).
 */
export function isTerminalAgentStatus(status: AgentStatus): boolean {
  return status.type === "stopped" || status.type === "failed";
}

/**
 * Derives Pause / Resume / Stop / Send enablement from {@link AgentStatus}.
 * Mirrors domain transitions: pause from running/waiting_*, resume from paused,
 * stop from any non-terminal status.
 */
export function agentActionFlags(status: AgentStatus): AgentActionFlags {
  const terminal = isTerminalAgentStatus(status);
  const type = status.type;
  return {
    canPause:
      type === "running" ||
      type === "waiting_permission" ||
      type === "waiting_limit",
    canResume: type === "paused",
    canStop: !terminal,
    canSend: !terminal && type !== "created",
  };
}

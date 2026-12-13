import type { AgentStatus } from "../../generated";

/** Which agent controls are enabled for the current status. */
export type AgentActionFlags = {
  readonly canPause: boolean;
  readonly canResume: boolean;
  readonly canStop: boolean;
  readonly canSend: boolean;
};

/**
 * Derives Pause / Resume / Stop / Send enablement from {@link AgentStatus}.
 * Mirrors domain transitions: pause from running/waiting_*, resume from paused,
 * stop from any non-terminal status.
 */
export function agentActionFlags(status: AgentStatus): AgentActionFlags {
  const type = status.type;
  const terminal = type === "stopped" || type === "failed";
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

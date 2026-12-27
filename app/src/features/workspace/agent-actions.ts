import type { SessionAgentCommand } from "../../api";
import type { IconName } from "../../ui";
import type { Agent, AgentStatus } from "../../generated";

/** Which agent controls are enabled for the current status. */
export type AgentActionFlags = {
  readonly canPause: boolean;
  readonly canResume: boolean;
  readonly canStop: boolean;
};

/**
 * True for statuses where the agent session is finished (`stopped` / `failed`).
 */
export function isTerminalAgentStatus(status: AgentStatus): boolean {
  return status.type === "stopped" || status.type === "failed";
}

/**
 * Derives Pause / Resume / Stop enablement from {@link AgentStatus}.
 * Mirrors the daemon: pause from running/waiting_*, resume from paused, stopped or failed,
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
    // A stopped or failed agent starts again with its session.
    canResume: type === "paused" || terminal,
    canStop: !terminal,
  };
}

/**
 * An agent can be removed while it has no live session; the coordinator stays.
 */
export function canRemoveAgent(agent: Agent): boolean {
  const type = agent.status.type;
  return (
    agent.kind !== "coordinator" &&
    (type === "created" || type === "asleep" || isTerminalAgentStatus(agent.status))
  );
}

/** The one session button an agent offers: Start now, Wake now or Sleep now. */
export type AgentSessionAction = {
  readonly command: SessionAgentCommand;
  readonly label: string;
  readonly icon: IconName;
};

/**
 * Session button for `status`: Start now while queued for a slot, Wake now while asleep,
 * Sleep now while idle or waiting on a limit with a live session; otherwise none.
 */
export function agentSessionAction(
  status: AgentStatus,
  queued: boolean,
  limitAsleep: boolean,
): AgentSessionAction | null {
  if (queued && (status.type === "created" || status.type === "asleep")) {
    return { command: "start_queued_now", label: "Start now", icon: "power" };
  }
  if (status.type === "asleep") {
    return { command: "wake_agent", label: "Wake now", icon: "power" };
  }
  if (status.type === "idle" || (status.type === "waiting_limit" && !limitAsleep)) {
    return { command: "sleep_agent", label: "Sleep now", icon: "moon" };
  }
  return null;
}

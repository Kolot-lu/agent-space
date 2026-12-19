import type { Agent } from "../../generated";

/** Pause / resume / stop callbacks shared by the agent detail views. */
export type AgentActionHandlers = {
  readonly onPause?: (agent: Agent) => void | Promise<void>;
  readonly onResume?: (agent: Agent) => void | Promise<void>;
  readonly onStop?: (agent: Agent) => void | Promise<void>;
};

/** Runs one agent action and surfaces failures on the detail view. */
export type AgentRunAction = (
  action: ((agent: Agent) => void | Promise<void>) | undefined,
  agent: Agent,
) => Promise<void>;

import { mount } from "nsh";
import { Window } from "nsh/desktop";
import type { Agent } from "../src/generated";
import { AgentDetail, SAMPLE_AGENTS } from "../src/features/workspace";

const PAUSED: Agent =
  SAMPLE_AGENTS.find((a) => a.status.type === "paused") ?? SAMPLE_AGENTS[0]!;

/** Paused agent detail: Resume enabled, Pause disabled. */
mount(() => (
  <Window id="main">
    <AgentDetail agent={PAUSED} />
  </Window>
));

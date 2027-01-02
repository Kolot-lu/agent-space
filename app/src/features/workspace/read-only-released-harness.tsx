import type { Agent } from "../../generated";
import { mountAgentCard } from "./read-only-card-mount";
import { SAMPLE_AGENTS } from "./sample-agents";

/** A read-only agent that gave back every snapshot it had. */
const AGENT: Agent = {
  ...SAMPLE_AGENTS[0]!,
  workspace: {
    kind: "read_only",
    cwd: "/Users/me/code/shop-api/worktrees/reviewer/backend.ro",
    read_only: [],
  },
};

mountAgentCard(AGENT);

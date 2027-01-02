import type { Agent } from "../../generated";
import { mountAgentCard } from "./read-only-card-mount";
import { SAMPLE_AGENTS } from "./sample-agents";

const SNAPSHOT = "/Users/me/code/shop-api/worktrees/reviewer/backend.ro";

/** An agent whose role reads a repo and writes none: it works in a read-only copy. */
const AGENT: Agent = {
  ...SAMPLE_AGENTS[0]!,
  workspace: {
    kind: "read_only",
    cwd: SNAPSHOT,
    read_only: [{ repo: "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee", path: SNAPSHOT }],
  },
};

mountAgentCard(AGENT);

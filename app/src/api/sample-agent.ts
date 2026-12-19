import type { Agent, TokenUsage } from "../generated";

const EMPTY_USAGE: TokenUsage = {
  input: 0,
  output: 0,
  cache_read: 0,
  cache_write: 0,
};

/**
 * Minimal worker {@link Agent} for UI unit tests; override fields as needed.
 */
export function sampleAgent(overrides: Partial<Agent> = {}): Agent {
  return {
    id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    project_id: "11111111-1111-4111-8111-111111111111",
    name: "frontend",
    role: "frontend",
    kind: "worker",
    model: { provider: "cursor", model: "gpt-5" },
    permission_mode: "manual",
    status: { type: "running" },
    token_usage: EMPTY_USAGE,
    ...overrides,
  };
}
